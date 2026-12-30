//! POC-specific projection of accepted Universe state into runtime observations.

use std::collections::VecDeque;
use usf_core::field::{Field, FieldId};
use usf_core::runtime::{
    FieldContributionSnapshot, FieldEntrySnapshot, FieldProcedureSnapshot, FieldSnapshot,
    InspectableValue, MechanismStateSnapshot, ObservationContext, PhenomenonPropertySnapshot,
    PhenomenonSnapshot, ScaleObservationContext, ScaleSelection, SemanticStateSnapshot,
    SemanticSubjectParticipant, SemanticSubjectSnapshot, SpatialExtent, UniverseSnapshot,
};

use crate::{
    orbit::OrbitalCoordinator,
    usf_content::{
        fields::{
            gravity::{GravitationalField, GravityFieldProcedure},
            mass::{MassField, MassFieldProcedure},
        },
        phenomena::point_mass::{
            PointMassBody, POINT_MASS_DENSITY_PROPERTY_ID, POINT_MASS_POSITION_PROPERTY_ID,
            POINT_MASS_RADIUS_PROPERTY_ID, POINT_MASS_TYPE_ID, POINT_MASS_VELOCITY_PROPERTY_ID,
        },
        semantic_states::orbit::OrbitalSemanticStateInstance,
    },
};

use super::PocUniverseState;
use crate::usf_content::semantic_states::orbit::ORBITAL_CLASSIFICATION_DEFINITION_ID;
use crate::usf_content::universes::poc::PocScale;

pub(super) fn snapshot(state: &PocUniverseState, context: &ObservationContext) -> UniverseSnapshot {
    if context.scale.is_all() {
        return all_scales_snapshot(state, context);
    }
    let Some(_) = state.definition.content().geometry else {
        return gravity_snapshot(state, context);
    };
    let mut geometry = super::geometry_runtime::observation::snapshot(state, context);
    if state.definition.gravity_scale_domains().next().is_none() {
        return geometry;
    }
    let mut gravity = gravity_snapshot(state, context);
    gravity.fields.append(&mut geometry.fields);
    gravity
        .field_contributions
        .append(&mut geometry.field_contributions);
    gravity
        .semantic_states
        .append(&mut geometry.semantic_states);
    gravity.phenomena.append(&mut geometry.phenomena);
    gravity
        .spatial_geometry
        .append(&mut geometry.spatial_geometry);
    gravity
        .phenomenon_relations
        .append(&mut geometry.phenomenon_relations);
    gravity
        .spatial_chart_mappings
        .append(&mut geometry.spatial_chart_mappings);
    gravity.spatial_extent = match (gravity.spatial_extent, geometry.spatial_extent) {
        (Some(gravity), Some(geometry)) => Some(union_extents(gravity, geometry)),
        (Some(extent), None) | (None, Some(extent)) => Some(extent),
        (None, None) => None,
    };
    gravity.status = format!("{} · geometry", gravity.status);
    gravity
}

fn union_extents(left: SpatialExtent, right: SpatialExtent) -> SpatialExtent {
    let delta = std::array::from_fn::<_, 3, _>(|axis| right.center[axis] - left.center[axis]);
    let distance = delta.iter().map(|value| value * value).sum::<f64>().sqrt();
    if left.radius >= distance + right.radius {
        return left;
    }
    if right.radius >= distance + left.radius {
        return right;
    }
    if distance == 0.0 {
        return SpatialExtent {
            center: left.center,
            radius: left.radius.max(right.radius),
        };
    }
    let radius = (distance + left.radius + right.radius) * 0.5;
    let shift = (radius - left.radius) / distance;
    SpatialExtent {
        center: std::array::from_fn(|axis| left.center[axis] + delta[axis] * shift),
        radius,
    }
}

fn gravity_snapshot(state: &PocUniverseState, context: &ObservationContext) -> UniverseSnapshot {
    let scale = state
        .selected_scale(context)
        .or_else(|| state.definition.gravity_scale_domains().next())
        .unwrap_or_else(|| state.definition.scale_domains()[0]);
    if state.definition.scale_content(scale).is_none() {
        return empty_scale_snapshot(state, scale);
    }
    let transition = state.transition_state_at(scale);
    let semantic = transition.coordinator();
    let semantic_state = state
        .semantic_state_at(scale)
        .expect("the POC installs its orbital Semantic State");
    let masses = state
        .point_masses(scale)
        .expect("the selected POC scale is installed");
    let names = crate::ecs_integration::point_mass_names(state.app.world(), scale);
    let empty_history = VecDeque::new();
    let history = state.history.get(&scale).unwrap_or(&empty_history);
    let scale_labels = state
        .definition
        .scale_domains()
        .iter()
        .map(|scale| scale.label().to_string())
        .collect();
    let phenomena = phenomenon_snapshots(scale, &masses, &names);
    let spatial_extent = aggregate_extent(&phenomena);

    UniverseSnapshot {
        seed: state.seed,
        update_count: state.update_count,
        status: simulation_status(semantic),
        scales: scale_labels,
        scale_contexts: scale_contexts(state),
        selected_scale: Some(scale.label().to_string()),
        spatial_extent,
        fields: field_snapshots(state, scale),
        field_contributions: field_contribution_snapshots(state, scale),
        semantic_states: semantic_state_snapshots(scale, &semantic_state, &masses),
        mechanism_states: mechanism_state_snapshots(scale, &transition),
        phenomena,
        spatial_geometry: Vec::new(),
        phenomenon_relations: Vec::new(),
        spatial_charts: Vec::new(),
        spatial_chart_mappings: Vec::new(),
        trajectories: super::trajectory_observation::snapshots(
            history,
            scale.label().to_string(),
            &masses,
            state.definition.settings_at(scale),
            semantic,
            &semantic_state,
            transition.gravity_baseline_acceleration(),
        ),
    }
}

fn empty_scale_snapshot(state: &PocUniverseState, scale: PocScale) -> UniverseSnapshot {
    UniverseSnapshot {
        seed: state.seed,
        update_count: state.update_count,
        status: format!("No gravity-authored content at POC scale {}", scale.label()),
        scales: state
            .definition
            .scale_domains()
            .iter()
            .map(|scale| scale.label().to_string())
            .collect(),
        scale_contexts: scale_contexts(state),
        selected_scale: Some(scale.label().to_string()),
        spatial_extent: None,
        fields: Vec::new(),
        field_contributions: Vec::new(),
        semantic_states: Vec::new(),
        mechanism_states: Vec::new(),
        phenomena: Vec::new(),
        spatial_geometry: Vec::new(),
        phenomenon_relations: Vec::new(),
        spatial_charts: Vec::new(),
        spatial_chart_mappings: Vec::new(),
        trajectories: Vec::new(),
    }
}

fn all_scales_snapshot(state: &PocUniverseState, context: &ObservationContext) -> UniverseSnapshot {
    let scales = state.definition.scale_domains();
    let first = scales
        .first()
        .copied()
        .expect("a running POC Universe has at least one scale");
    let mut combined = if state.definition.content().geometry.is_some() {
        super::geometry_runtime::observation::snapshot(state, context)
    } else {
        empty_scale_snapshot(state, first)
    };

    for scale in state
        .definition
        .gravity_scale_domains()
        .filter(|scale| scale_meets_composite_floor(*scale, context))
    {
        let next = gravity_snapshot(
            state,
            &ObservationContext {
                scale: ScaleSelection::Specific(scale.label().to_string()),
                ..ObservationContext::default()
            },
        );
        combined.fields.extend(next.fields);
        combined
            .field_contributions
            .extend(next.field_contributions);
        combined.semantic_states.extend(next.semantic_states);
        combined.mechanism_states.extend(next.mechanism_states);
        combined.phenomena.extend(next.phenomena);
        combined.spatial_geometry.extend(next.spatial_geometry);
        combined
            .phenomenon_relations
            .extend(next.phenomenon_relations);
        combined.trajectories.extend(next.trajectories);
    }
    combined.selected_scale = None;
    combined.spatial_extent = None;
    combined.status = format!("{} · all {} scale domains", combined.status, scales.len());
    combined
}

fn scale_meets_composite_floor(scale: PocScale, context: &ObservationContext) -> bool {
    context
        .view_demand
        .as_ref()
        .and_then(|demand| demand.scale_floor.as_deref())
        .is_none_or(|floor| {
            floor
                .parse::<i32>()
                .is_ok_and(|floor| scale.label() >= floor)
        })
}

fn scale_contexts(state: &PocUniverseState) -> Vec<ScaleObservationContext> {
    let epoch = state
        .app
        .world()
        .get_resource::<crate::ecs_integration::PocSimulationClock>()
        .map_or(0.0, |clock| clock.0);
    let canonical_spatial_unit = state
        .definition
        .scale_domains()
        .iter()
        .filter_map(|&scale| state.definition.scale_domain(scale))
        .find(|domain| domain.parent.is_none())
        .map(|content| content.spacetime.spatial_unit_name)
        .unwrap_or("canonical length");
    state
        .definition
        .scale_domains()
        .iter()
        .filter_map(|&scale| {
            let domain = state.definition.scale_domain(scale)?;
            let mapping = domain.spacetime;
            let coordinate_origin = state
                .definition
                .gravity_scale_relations()
                .iter()
                .find(|relation| relation.detail_scale == scale)
                .map(|relation| relation.aggregate);
            Some(ScaleObservationContext {
                scale: scale.label().to_string(),
                parent_scale: domain.parent.map(|parent| parent.label().to_string()),
                canonical_epoch: epoch,
                local_epoch: mapping.local_time(epoch)?,
                local_time_rate: mapping.local_time_rate_at(epoch),
                local_time_rate_acceleration: mapping.local_time_rate_acceleration,
                clock_unit_scale: mapping.clock_unit_scale,
                semantic_time_rate: mapping.semantic_time_rate,
                canonical_length_per_local_unit: mapping.spatial_unit,
                coordinate_origin,
                coordinate_frame: coordinate_origin.map_or_else(
                    || format!("scale-{}", scale.label()),
                    |origin| format!("relative-to-phenomenon-{}", origin.get()),
                ),
                spatial_unit: mapping.spatial_unit_name.into(),
                time_unit: mapping.time_unit_name.into(),
                canonical_spatial_unit: canonical_spatial_unit.into(),
                canonical_time_unit: state.definition.content().canonical_time_unit.into(),
            })
        })
        .collect()
}

fn mechanism_state_snapshots(
    scale: PocScale,
    transition: &crate::runtime::transition::PocTransitionState,
) -> Vec<MechanismStateSnapshot> {
    let progress = transition.coordinator().classifier.progress();
    vec![
        MechanismStateSnapshot {
            definition_id: crate::usf_content::classifiers::orbit::OrbitalClassifier::DEFINITION_ID
                .into(),
            scale: scale.label().to_string(),
            value: InspectableValue::Record {
                type_name: std::any::type_name::<
                    crate::usf_content::classifiers::orbit::ClassificationProgress,
                >()
                .into(),
                fields: vec![
                    (
                        "pair".into(),
                        progress.pair.map_or(InspectableValue::None, |pair| {
                            InspectableValue::Sequence(vec![
                                InspectableValue::PhenomenonRef(pair.first),
                                InspectableValue::PhenomenonRef(pair.second),
                            ])
                        }),
                    ),
                    (
                        "source_field".into(),
                        progress
                            .source_field
                            .map_or(InspectableValue::None, |field| {
                                InspectableValue::Text(field.as_str().into())
                            }),
                    ),
                    (
                        "consecutive_observations".into(),
                        InspectableValue::Scalar(progress.consecutive_observations.into()),
                    ),
                    (
                        "required_observations".into(),
                        InspectableValue::Scalar(progress.required_observations.into()),
                    ),
                ],
            },
        },
        MechanismStateSnapshot {
            definition_id: "poc.gravity.active-evolution-kernel".into(),
            scale: scale.label().to_string(),
            value: InspectableValue::Text(
                transition
                    .coordinator()
                    .active_kernel_definition_id()
                    .into(),
            ),
        },
    ]
}

fn field_snapshots(state: &PocUniverseState, scale: PocScale) -> Vec<FieldSnapshot> {
    let label = scale.label().to_string();
    let mass = crate::ecs_integration::with_field::<MassField, _>(
        &state.app.world(),
        FieldId::new(MassField::DEFINITION_ID).as_str(),
        scale,
        |field| mass_field_snapshot(field, &label),
    );
    let gravity = crate::ecs_integration::with_field::<GravitationalField, _>(
        &state.app.world(),
        FieldId::new(GravitationalField::DEFINITION_ID).as_str(),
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

fn field_contribution_snapshots(
    state: &PocUniverseState,
    scale: PocScale,
) -> Vec<FieldContributionSnapshot> {
    let procedures = crate::ecs_integration::with_field::<MassField, _>(
        &state.app.world(),
        MassField::DEFINITION_ID,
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
        GravitationalField::DEFINITION_ID,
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

fn semantic_state_snapshots(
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
        value: super::semantic_state_projection::orbital_semantic_state_value(state),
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
        center: barycenter.0,
        radius,
    })
}

fn simulation_status(semantic: &OrbitalCoordinator) -> String {
    let perturbation = semantic.diagnostics.perturbation_ratio.map_or_else(
        || "perturbation ratio not evaluated".to_owned(),
        |ratio| format!("perturbation ratio {ratio:.3e}"),
    );
    format!("Ready · {} · {}", semantic.diagnostics.reason, perturbation)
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
            name: names
                .get(&body.id())
                .cloned()
                .unwrap_or_else(|| format!("Spherical mass {}", body.id().get())),
            kind: definition.name.clone(),
            parent_id: None,
            spatial_extent: Some(SpatialExtent {
                center: body.state().position.0,
                radius: body.state().radius,
            }),
            representation_targets: Vec::new(),
        })
        .collect::<Vec<_>>();
    body_snapshots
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
