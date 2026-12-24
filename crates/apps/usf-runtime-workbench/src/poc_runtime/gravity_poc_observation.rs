//! POC-specific projection of gravity state into runtime observation snapshots.

use crate::runtime_api::{
    FieldEntrySnapshot, FieldPhenomenonMembershipSnapshot, FieldSnapshot, InspectableValue,
    ObservationContext, PhenomenonPropertySnapshot, PhenomenonSnapshot, SemanticStateSnapshot,
    SpatialExtent, UniverseSnapshot,
};
use usf_core::field::{FieldId, FieldInstance, FieldRead};

use usf_poc::{
    fields::{
        gravity::GravitationalField,
        mass::{MassField, MassSourceField},
        mass_contributors::MassFieldContributors,
    },
    gravity::{PointMass, Vec3},
    orbital::{OrbitalCoordinator, OrbitalSemanticStateInstance},
    phenomena::{
        MASS_A_ID, MASS_B_ID, POINT_MASS_DENSITY_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
        POINT_MASS_RADIUS_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
        UNIVERSE_ID,
    },
};

use super::super::orbital_inspection::ORBITAL_STATE_DEFINITION_ID;
use super::GravityState;
use usf_poc::bevy::gravity::POINT_MASS_SCALE;

pub(super) fn snapshot(state: &GravityState, context: &ObservationContext) -> UniverseSnapshot {
    let scale = GravityState::selected_scale(context);
    let runtime = state.gravity_runtime();
    let semantic = runtime.coordinator();
    let contributors = runtime.mass_contributors();
    let semantic_state = state
        .semantic_state()
        .expect("the Gravity POC installs its orbital Semantic State");
    let masses = state
        .point_masses(POINT_MASS_SCALE)
        .expect("the Gravity POC installs PointMass Phenomena at Scale 0");
    let scale_labels = state
        .universe
        .spatial_scales()
        .iter()
        .map(|scale| scale.label().to_string())
        .collect();

    UniverseSnapshot {
        seed: state.seed,
        update_count: state.update_count,
        status: simulation_status(semantic, runtime.step_error()),
        scales: scale_labels,
        fields: field_snapshots(state, scale),
        field_phenomenon_memberships: field_memberships(contributors),
        semantic_states: semantic_state_snapshots(&semantic_state, &masses),
        phenomena: phenomenon_snapshots(&masses),
        trajectories: super::trajectory::snapshots(
            &state.history,
            &masses,
            state.definition.settings(),
            semantic,
            &semantic_state,
            contributors,
        ),
    }
}

fn field_snapshots(state: &GravityState, scale: Option<super::SpatialScale>) -> Vec<FieldSnapshot> {
    let Some(scale) = scale else {
        return Vec::new();
    };
    let label = scale.label().to_string();
    let mass = state
        .universe
        .field_instance::<MassField>(&FieldId::new(MassField::DEFINITION_ID), scale)
        .map(|field| mass_field_snapshot(field, &label));
    let gravity = state
        .universe
        .field_instance::<GravitationalField>(
            &FieldId::new(GravitationalField::DEFINITION_ID),
            scale,
        )
        .map(|field| FieldSnapshot {
            id: field.id().as_str().into(),
            scale: label,
            name: "Gravitational acceleration".into(),
            representation: "Analytical uniform-sphere acceleration field".into(),
            address_type: std::any::type_name::<Vec3>().into(),
            value_type: std::any::type_name::<Vec3>().into(),
            entries: Vec::new(),
        });
    [mass, gravity].into_iter().flatten().collect()
}

fn field_memberships(
    contributors: &MassFieldContributors,
) -> Vec<FieldPhenomenonMembershipSnapshot> {
    vec![FieldPhenomenonMembershipSnapshot {
        field_id: MassField::DEFINITION_ID.into(),
        phenomenon_ids: contributors.ids().iter().copied().collect(),
        editable_phenomenon_type_ids: vec![POINT_MASS_TYPE_ID.into()],
    }]
}

fn semantic_state_snapshots(
    state: &OrbitalSemanticStateInstance,
    masses: &[PointMass],
) -> Vec<SemanticStateSnapshot> {
    vec![SemanticStateSnapshot {
        id: state.id().clone(),
        definition_id: ORBITAL_STATE_DEFINITION_ID.into(),
        subject_ids: state
            .subject()
            .pair()
            .map(|pair| vec![pair.first, pair.second])
            .unwrap_or_else(|| vec![UNIVERSE_ID]),
        spatial_extent: orbital_spatial_extent(state, masses),
        value: super::super::orbital_inspection::orbital_semantic_state_value(state),
        editable_property_ids: vec![usf_poc::orbital::ELEMENTS_PROPERTY_ID.into()],
    }]
}

fn orbital_spatial_extent(
    state: &OrbitalSemanticStateInstance,
    masses: &[PointMass],
) -> Option<SpatialExtent> {
    let pair = state.subject().pair()?;
    let elements = state.state().elements?;
    let first = masses.iter().find(|mass| mass.id() == pair.first)?;
    let second = masses.iter().find(|mass| mass.id() == pair.second)?;
    let first_mass = first.state().mass();
    let second_mass = second.state().mass();
    let total_mass = first_mass + second_mass;
    if !total_mass.is_finite() || total_mass <= 0.0 {
        return None;
    }
    let maximum_separation = elements.semi_major_axis * (1.0 + elements.eccentricity);
    let radius = (maximum_separation * second_mass / total_mass + first.state().radius)
        .max(maximum_separation * first_mass / total_mass + second.state().radius);
    radius.is_finite().then_some(SpatialExtent {
        center: state.state().barycenter.0,
        radius,
    })
}

fn simulation_status(
    semantic: &OrbitalCoordinator,
    error: Option<&usf_poc::transition_error::OrbitalTransitionError>,
) -> String {
    error.map_or_else(
        || {
            format!(
                "Ready · {} · perturbation ratio {:.3e}",
                semantic.diagnostics.reason, semantic.diagnostics.perturbation_ratio
            )
        },
        |error| format!("Simulation step failed: {error}"),
    )
}

pub(super) fn mass_field_snapshot(field: &FieldInstance<MassField>, scale: &str) -> FieldSnapshot {
    let entries = field
        .representation()
        .mass_sources()
        .iter()
        .map(|source| source.position)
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
        name: "Mass density".into(),
        representation: "Analytical uniform-sphere density; source centers are enumerable".into(),
        address_type: std::any::type_name::<Vec3>().into(),
        value_type: "f64".into(),
        entries,
    }
}

pub(super) fn phenomenon_snapshots(bodies: &[PointMass]) -> Vec<PhenomenonSnapshot> {
    let body_snapshots = bodies
        .iter()
        .map(|body| PhenomenonSnapshot {
            id: body.id(),
            type_id: Some(POINT_MASS_TYPE_ID.into()),
            properties: point_mass_properties(body),
            name: point_mass_name(body.id()),
            kind: "Uniform-density sphere".into(),
            parent_id: Some(UNIVERSE_ID),
            spatial_extent: Some(SpatialExtent {
                center: body.state().position.0,
                radius: body.state().radius,
            }),
            representation_targets: Vec::new(),
        })
        .collect::<Vec<_>>();
    let universe_extent = aggregate_extent(&body_snapshots);
    std::iter::once(PhenomenonSnapshot {
        id: UNIVERSE_ID,
        type_id: None,
        properties: Vec::new(),
        name: "Universe".into(),
        kind: "POC grouping root".into(),
        parent_id: None,
        spatial_extent: universe_extent,
        representation_targets: Vec::new(),
    })
    .chain(body_snapshots)
    .collect()
}

fn aggregate_extent(phenomena: &[PhenomenonSnapshot]) -> Option<SpatialExtent> {
    let mut spheres = phenomena.iter().filter_map(|item| item.spatial_extent);
    let first = spheres.next()?;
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
    Some(SpatialExtent { center, radius })
}

pub(super) fn point_mass_name(id: usf_core::phenomenon::PhenomenonId) -> String {
    match id {
        MASS_A_ID => "Mass A".into(),
        MASS_B_ID => "Mass B".into(),
        _ => format!("Mass {}", id.get()),
    }
}

pub(super) fn point_mass_properties(body: &PointMass) -> Vec<PhenomenonPropertySnapshot> {
    let total_mass = usf_poc::mass_classifier::classify(body.state())
        .expect("a live spherical mass has a valid mass classification")
        .total_mass;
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
