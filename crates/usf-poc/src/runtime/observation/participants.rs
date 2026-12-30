//! Semantic State and Phenomenon projections for gravity-domain observations.

use usf_core::runtime::{
    InspectableValue, PhenomenonPropertySnapshot, PhenomenonSnapshot, SemanticStateSnapshot,
    SemanticSubjectParticipant, SemanticSubjectSnapshot, SpatialExtent,
};

use crate::usf_content::semantic_states::orbit::ORBITAL_CLASSIFICATION_DEFINITION_ID;
use crate::usf_content::universes::poc::PocScale;
use crate::usf_content::{
    phenomena::point_mass::{
        POINT_MASS_DENSITY_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
        POINT_MASS_RADIUS_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
        PointMassBody,
    },
    semantic_states::orbit::OrbitalSemanticStateInstance,
};

pub(super) fn semantic_state_snapshots(
    scale: PocScale,
    state: &OrbitalSemanticStateInstance,
    masses: &[PointMassBody],
) -> Vec<SemanticStateSnapshot> {
    let mut snapshots = masses
        .iter()
        .map(|body| {
            let semantic = crate::usf_content::semantic_states::spherical_mass::instance(
                body.id(),
                *body.state(),
            );
            let mass = body.state();
            SemanticStateSnapshot {
                id: semantic.id().clone(),
                scale: scale.label().to_string(),
                realization_id: None,
                definition_id: crate::usf_content::semantic_states::spherical_mass::DEFINITION_ID
                    .into(),
                subject: SemanticSubjectSnapshot::Phenomenon(body.id()),
                spatial_extent: Some(SpatialExtent {
                    chart_id: None,
                    center: mass.position.0,
                    radius: mass.radius,
                }),
                value: InspectableValue::Record {
                    type_name: std::any::type_name::<
                        crate::usf_content::semantic_states::spherical_mass::SphericalMass,
                    >()
                    .into(),
                    fields: vec![
                        (
                            "position".into(),
                            InspectableValue::Vector(mass.position.0.to_vec()),
                        ),
                        (
                            "velocity".into(),
                            InspectableValue::Vector(mass.velocity.0.to_vec()),
                        ),
                        ("radius".into(), InspectableValue::Scalar(mass.radius)),
                        (
                            "average_density".into(),
                            InspectableValue::Scalar(mass.average_density),
                        ),
                        (
                            "total_mass".into(),
                            InspectableValue::Scalar(mass.total_mass),
                        ),
                    ],
                },
                editable_property_ids: Vec::new(),
            }
        })
        .collect::<Vec<_>>();
    snapshots.push(SemanticStateSnapshot {
        id: state.id().clone(),
        scale: scale.label().to_string(),
        realization_id: None,
        definition_id: ORBITAL_CLASSIFICATION_DEFINITION_ID.into(),
        subject: semantic_subject_snapshot(state.subject()),
        spatial_extent: orbital_spatial_extent(state, masses),
        value: super::super::semantic_state_projection::orbital_semantic_state_value(state),
        editable_property_ids: vec![
            crate::usf_content::semantic_states::orbit::ELEMENTS_PROPERTY_ID.into(),
        ],
    });
    snapshots
}

pub(super) fn semantic_subject_snapshot(
    subject: &crate::usf_content::semantic_states::orbit::OrbitalClassificationSubject,
) -> SemanticSubjectSnapshot {
    use crate::usf_content::semantic_states::orbit::OrbitalClassificationSubject;

    match subject {
        OrbitalClassificationSubject::Universe => SemanticSubjectSnapshot::Universe,
        OrbitalClassificationSubject::Pair { source_field, pair } => {
            SemanticSubjectSnapshot::Relationship {
                kind: "orbit-under-field".into(),
                participants: vec![
                    SemanticSubjectParticipant::Phenomenon(pair.first),
                    SemanticSubjectParticipant::Phenomenon(pair.second),
                    SemanticSubjectParticipant::Field(source_field.as_str().into()),
                ],
            }
        }
    }
}

fn orbital_spatial_extent(
    state: &OrbitalSemanticStateInstance,
    masses: &[PointMassBody],
) -> Option<SpatialExtent> {
    let pair = state.subject().pair()?;
    let crate::usf_content::semantic_states::orbit::OrbitalClassification::EllipticPair {
        elements,
        barycenter,
        ..
    } = state.state()
    else {
        return None;
    };
    let first = masses.iter().find(|mass| mass.id() == pair.first)?;
    let second = masses.iter().find(|mass| mass.id() == pair.second)?;
    let first_mass = first.state().mass()?;
    let second_mass = second.state().mass()?;
    let total_mass = first_mass + second_mass;
    if !total_mass.is_finite() || total_mass <= 0.0 {
        return None;
    }
    let maximum_separation = elements.semi_major_axis * (1.0 + elements.eccentricity);
    let radius = (maximum_separation * second_mass / total_mass + first.state().radius)
        .max(maximum_separation * first_mass / total_mass + second.state().radius);
    radius.is_finite().then_some(SpatialExtent {
        chart_id: None,
        center: barycenter.0,
        radius,
    })
}

pub(super) fn phenomenon_snapshots(
    scale: PocScale,
    bodies: &[PointMassBody],
    names: &std::collections::BTreeMap<usf_core::phenomenon::PhenomenonId, String>,
) -> Vec<PhenomenonSnapshot> {
    let definition = crate::usf_content::phenomena::point_mass::PointMass::definition();
    let body_snapshots = bodies
        .iter()
        .map(|body| PhenomenonSnapshot {
            id: body.id(),
            realization_id: None,
            scale: scale.label().to_string(),
            type_id: Some(POINT_MASS_TYPE_ID.into()),
            properties: point_mass_properties(body),
            editable_property_ids: vec![
                POINT_MASS_RADIUS_PROPERTY_ID.into(),
                POINT_MASS_DENSITY_PROPERTY_ID.into(),
                POINT_MASS_POSITION_PROPERTY_ID.into(),
                POINT_MASS_VELOCITY_PROPERTY_ID.into(),
            ],
            creation_property_ids: vec![
                POINT_MASS_RADIUS_PROPERTY_ID.into(),
                POINT_MASS_DENSITY_PROPERTY_ID.into(),
                POINT_MASS_POSITION_PROPERTY_ID.into(),
                POINT_MASS_VELOCITY_PROPERTY_ID.into(),
            ],
            name: names
                .get(&body.id())
                .cloned()
                .unwrap_or_else(|| format!("Spherical mass {}", body.id().get())),
            kind: definition.name.clone(),
            parent_id: None,
            spatial_extent: Some(SpatialExtent {
                chart_id: None,
                center: body.state().position.0,
                radius: body.state().radius,
            }),
            representation_targets: Vec::new(),
        })
        .collect::<Vec<_>>();
    body_snapshots
}

pub(super) fn aggregate_extent(phenomena: &[PhenomenonSnapshot]) -> Option<SpatialExtent> {
    let mut spheres = phenomena.iter().filter_map(|item| item.spatial_extent);
    let first = spheres.next()?;
    if spheres
        .clone()
        .any(|sphere| sphere.chart_id != first.chart_id)
    {
        return None;
    }
    let mut minimum = std::array::from_fn::<_, 3, _>(|axis| first.center[axis] - first.radius);
    let mut maximum = std::array::from_fn::<_, 3, _>(|axis| first.center[axis] + first.radius);
    for sphere in spheres {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(sphere.center[axis] - sphere.radius);
            maximum[axis] = maximum[axis].max(sphere.center[axis] + sphere.radius);
        }
    }
    let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let radius = phenomena
        .iter()
        .filter_map(|item| item.spatial_extent)
        .map(|sphere| {
            let distance_squared: f64 = (0..3)
                .map(|axis| (sphere.center[axis] - center[axis]).powi(2))
                .sum();
            distance_squared.sqrt() + sphere.radius
        })
        .fold(0.0, f64::max);
    Some(SpatialExtent {
        chart_id: first.chart_id,
        center,
        radius,
    })
}

pub(super) fn point_mass_properties(body: &PointMassBody) -> Vec<PhenomenonPropertySnapshot> {
    let total_mass = body.state().total_mass;
    vec![
        PhenomenonPropertySnapshot {
            id: "mass".into(),
            value: InspectableValue::Opaque {
                type_name: "Derived mass".into(),
                summary: format!("{total_mass:.8} · radius and average density"),
            },
        },
        PhenomenonPropertySnapshot {
            id: POINT_MASS_RADIUS_PROPERTY_ID.into(),
            value: InspectableValue::Scalar(body.state().radius),
        },
        PhenomenonPropertySnapshot {
            id: POINT_MASS_DENSITY_PROPERTY_ID.into(),
            value: InspectableValue::Scalar(body.state().average_density),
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
