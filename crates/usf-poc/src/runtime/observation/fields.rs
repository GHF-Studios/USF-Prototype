//! Field metadata and procedure projections for gravity-domain observations.

use usf_core::field::{Field, FieldId};
use usf_core::runtime::{
    FieldContributionSnapshot, FieldEntrySnapshot, FieldProcedureSnapshot, FieldSnapshot,
    InspectableValue,
};

use crate::usf_content::fields::{
    gravity::{GravitationalField, GravityFieldProcedure},
    mass::{MassField, MassFieldProcedure},
};
use crate::usf_content::universes::poc::PocScale;

use super::super::PocUniverseState;

pub(super) fn field_snapshots(state: &PocUniverseState, scale: PocScale) -> Vec<FieldSnapshot> {
    let label = scale.label().to_string();
    let mass = crate::ecs_integration::with_field::<MassField, _>(
        &state.app.world(),
        &FieldId::new(MassField::DEFINITION_ID),
        scale,
        |field| mass_field_snapshot(field, &label),
    );
    let gravity = crate::ecs_integration::with_field::<GravitationalField, _>(
        &state.app.world(),
        &FieldId::new(GravitationalField::DEFINITION_ID),
        scale,
        |_| {
            let definition = GravitationalField::definition();
            FieldSnapshot {
                id: GravitationalField::DEFINITION_ID.into(),
                scale: label,
                name: definition.name,
                representation: definition.description,
                address_type: definition.address_type,
                value_type: definition.value_type,
                entries: Vec::new(),
            }
        },
    );
    [mass, gravity].into_iter().flatten().collect()
}

pub(super) fn field_contribution_snapshots(
    state: &PocUniverseState,
    scale: PocScale,
) -> Vec<FieldContributionSnapshot> {
    let procedures = crate::ecs_integration::with_field::<MassField, _>(
        &state.app.world(),
        &FieldId::new(MassField::DEFINITION_ID),
        scale,
        |field| {
            field
                .procedures()
                .iter()
                .map(|procedure| match procedure {
                    MassFieldProcedure::BaselineDensity(density) => FieldProcedureSnapshot {
                        id: "root-baseline".into(),
                        value: InspectableValue::Record {
                            type_name: "MassFieldBaseline".into(),
                            fields: vec![("density".into(), InspectableValue::Scalar(*density))],
                        },
                        removable: false,
                    },
                    MassFieldProcedure::UniformSphere(contribution) => FieldProcedureSnapshot {
                        id: contribution.identity.get().to_string(),
                        value: InspectableValue::Record {
                            type_name: "UniformSphereMassProcedure".into(),
                            fields: vec![
                                (
                                    "center".into(),
                                    InspectableValue::Vector(contribution.position.0.to_vec()),
                                ),
                                (
                                    "velocity".into(),
                                    InspectableValue::Vector(contribution.velocity.0.to_vec()),
                                ),
                                (
                                    "radius".into(),
                                    InspectableValue::Scalar(contribution.radius),
                                ),
                                (
                                    "average_density".into(),
                                    InspectableValue::Scalar(contribution.average_density),
                                ),
                                (
                                    "total_mass".into(),
                                    contribution
                                        .total_mass()
                                        .map_or(InspectableValue::None, InspectableValue::Scalar),
                                ),
                            ],
                        },
                        removable: true,
                    },
                })
                .collect::<Vec<_>>()
        },
    )
    .unwrap_or_default();
    let mut snapshots = vec![FieldContributionSnapshot {
        field_id: MassField::DEFINITION_ID.into(),
        scale: scale.label().to_string(),
        procedures,
    }];
    if let Some(procedures) = crate::ecs_integration::with_field::<GravitationalField, _>(
        &state.app.world(),
        &FieldId::new(GravitationalField::DEFINITION_ID),
        scale,
        |field| {
            field
                .procedures()
                .iter()
                .map(|procedure| match procedure {
                    GravityFieldProcedure::BaselineAcceleration(acceleration) => {
                        FieldProcedureSnapshot {
                            id: "root-baseline".into(),
                            value: InspectableValue::Vector(acceleration.0.to_vec()),
                            removable: false,
                        }
                    }
                    GravityFieldProcedure::SphericalMass(contribution) => FieldProcedureSnapshot {
                        id: contribution.identity.get().to_string(),
                        value: InspectableValue::Record {
                            type_name: "SphericalMassGravityInfluence".into(),
                            fields: vec![
                                (
                                    "center".into(),
                                    InspectableValue::Vector(contribution.position.0.to_vec()),
                                ),
                                (
                                    "radius".into(),
                                    InspectableValue::Scalar(contribution.radius),
                                ),
                                (
                                    "average_density".into(),
                                    InspectableValue::Scalar(contribution.average_density),
                                ),
                                (
                                    "total_mass".into(),
                                    contribution
                                        .total_mass()
                                        .map_or(InspectableValue::None, InspectableValue::Scalar),
                                ),
                            ],
                        },
                        removable: false,
                    },
                    GravityFieldProcedure::RelatedScaleMass {
                        source_scale,
                        contribution,
                    } => FieldProcedureSnapshot {
                        id: format!(
                            "scale-{}/{}",
                            source_scale.label(),
                            contribution.identity.get()
                        ),
                        value: InspectableValue::Record {
                            type_name: "RelatedScaleMassGravityInfluence".into(),
                            fields: vec![
                                (
                                    "source_scale".into(),
                                    InspectableValue::Scalar(source_scale.label() as f64),
                                ),
                                (
                                    "center_in_local_frame".into(),
                                    InspectableValue::Vector(contribution.position.0.to_vec()),
                                ),
                                (
                                    "radius_in_local_units".into(),
                                    InspectableValue::Scalar(contribution.radius),
                                ),
                                (
                                    "total_mass".into(),
                                    contribution
                                        .total_mass()
                                        .map_or(InspectableValue::None, InspectableValue::Scalar),
                                ),
                            ],
                        },
                        removable: false,
                    },
                })
                .collect()
        },
    ) {
        snapshots.push(FieldContributionSnapshot {
            field_id: GravitationalField::DEFINITION_ID.into(),
            scale: scale.label().to_string(),
            procedures,
        });
    }
    snapshots
}

pub(super) fn mass_field_snapshot(field: &MassField, scale: &str) -> FieldSnapshot {
    let definition = MassField::definition();
    let entries = field
        .contributions()
        .map(|contribution| contribution.position)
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
        id: MassField::DEFINITION_ID.into(),
        scale: scale.into(),
        name: definition.name,
        representation: definition.description,
        address_type: definition.address_type,
        value_type: definition.value_type,
        entries,
    }
}
