use super::*;
use crate::math::{Point3, geometry::Aabb3};

pub(super) fn belongs_to_scale(entity: &usf_ecs::EntityRef<'_>, scale: PocScale) -> bool {
    entity
        .get::<CubeRealization, TableStorage>()
        .is_some_and(|realization| realization.scale == scale)
        || entity
            .get::<PocScaleMembership, TableStorage>()
            .is_some_and(|membership| membership.0 == scale)
}

pub(super) fn field_entity(world: &WorldRef<'_>, scale: PocScale) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        let reference = world.entity(*entity);
        belongs_to_scale(&reference, scale)
            && reference
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_some()
    })
}

pub(super) fn realization_entity(
    world: &WorldRef<'_>,
    id: RealizationId,
) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        world
            .entity(*entity)
            .get::<CubeRealization, TableStorage>()
            .is_some_and(|realization| realization.id == id)
    })
}

pub(crate) fn logical_phenomenon_entity(
    world: &WorldRef<'_>,
    id: PhenomenonId,
) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        world
            .entity(*entity)
            .get::<Phenomenon<Cube>, TableStorage>()
            .is_some_and(|phenomenon| phenomenon.id() == id)
    })
}

pub(crate) fn owns_semantic_state(
    world: &WorldRef<'_>,
    id: &usf_core::semantic_state::SemanticStateId,
) -> bool {
    world.entities().any(|entity| {
        world
            .entity(entity)
            .get::<AcceptedSemanticState<SolidGeometry, String>, TableStorage>()
            .is_some_and(|state| state.state().id() == id)
    })
}

pub(super) fn semantic_entity(world: &WorldRef<'_>, id: RealizationId) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        world
            .entity(*entity)
            .get::<RealizationSubject, TableStorage>()
            .is_some_and(|subject| subject.0 == id)
    })
}

fn vector(values: [f64; 3]) -> InspectableValue {
    InspectableValue::Vector(values.to_vec())
}

struct CubeObservationProjection {
    phenomena: Vec<PhenomenonSnapshot>,
    geometry: Vec<SpatialGeometrySnapshot>,
    fields: Vec<FieldSnapshot>,
    contributions: Vec<FieldContributionSnapshot>,
    semantic_states: Vec<SemanticStateSnapshot>,
}

/// Build the cube projection from one ECS walk. The former path walked every
/// scale separately and then rescanned every entity to join a realization to
/// its logical Phenomenon and accepted Semantic State. In All-scales view that
/// made observation scale with `scales * entities` before those nested joins.
fn observation_projection(
    world: WorldRef<'_>,
    selected_scales: &[PocScale],
) -> CubeObservationProjection {
    let mut logical_names = BTreeMap::new();
    let mut realizations = BTreeMap::new();
    let mut phenomenon_by_realization = BTreeMap::new();
    let selected = selected_scales.iter().copied().collect::<BTreeSet<_>>();
    let mut geometry_snapshots = Vec::new();
    let mut semantic_states = BTreeMap::new();
    let mut contributions_by_scale = BTreeMap::new();
    for entity in world.entities() {
        let reference = world.entity(entity);
        if let (Some(phenomenon), Some(name)) = (
            reference.get::<Phenomenon<Cube>, TableStorage>(),
            reference.get::<CubeName, TableStorage>(),
        ) {
            logical_names.insert(phenomenon.id(), name.0.clone());
        }
        if let Some(realization) = reference.get::<CubeRealization, TableStorage>() {
            if selected.contains(&realization.scale) {
                realizations.insert(realization.id, realization.clone());
                let phenomenon_id = reference
                    .get::<Phenomenon<Cube>, TableStorage>()
                    .map(Phenomenon::id);
                if let Some(phenomenon_id) = phenomenon_id {
                    phenomenon_by_realization.insert(realization.id, phenomenon_id);
                }
                if let (Some(name), Some(mesh), Some(phenomenon_id)) = (
                    reference.get::<CubeName, TableStorage>(),
                    reference.get::<crate::usf_content::capabilities::mesh::Mesh, TableStorage>(),
                    phenomenon_id,
                ) {
                    geometry_snapshots.push(SpatialGeometrySnapshot {
                        phenomenon_id,
                        realization_id: Some(realization.id),
                        chart_id: Some(realization.chart_id),
                        scale: realization.scale.label().to_string(),
                        name: name.0.clone(),
                        vertices: mesh.0.vertices.iter().map(|vertex| vertex.0).collect(),
                        triangles: mesh.0.triangles.clone(),
                    });
                }
            }
        }
        if let (Some(subject), Some(accepted)) = (
            reference.get::<RealizationSubject, TableStorage>(),
            reference.get::<AcceptedSemanticState<SolidGeometry, String>, TableStorage>(),
        ) {
            let state = accepted.state();
            let value = state.state();
            semantic_states.insert(
                subject.0,
                SemanticStateSnapshot {
                    id: state.id().clone(),
                    definition_id: solid_geometry::DEFINITION_ID.into(),
                    scale: String::new(),
                    realization_id: Some(subject.0),
                    subject: SemanticSubjectSnapshot::FieldProcedure {
                        field_id: BoxField::DEFINITION_ID.into(),
                        procedure_id: state.subject().clone(),
                    },
                    spatial_extent: Some(SpatialExtent {
                        chart_id: None,
                        center: value
                            .bounds
                            .center()
                            .expect("accepted solid geometry has valid bounds")
                            .0,
                        radius: value
                            .bounds
                            .half_extent()
                            .expect("accepted solid geometry has valid bounds")
                            .magnitude(),
                    }),
                    value: InspectableValue::Record {
                        type_name: std::any::type_name::<SolidGeometry>().into(),
                        fields: vec![
                            (
                                "center".into(),
                                vector(
                                    value
                                        .bounds
                                        .center()
                                        .expect("accepted solid geometry has valid bounds")
                                        .0,
                                ),
                            ),
                            (
                                "half_extent".into(),
                                vector(
                                    value
                                        .bounds
                                        .half_extent()
                                        .expect("accepted solid geometry has valid bounds")
                                        .0,
                                ),
                            ),
                        ],
                    },
                    // This state is an accepted view of its Box Field
                    // procedure. The POC edits that procedure through Field
                    // commands; it does not accept direct Semantic-State edits.
                    editable_property_ids: Vec::new(),
                },
            );
        }
        if let (Some(membership), Some(field)) = (
            reference.get::<PocScaleMembership, TableStorage>(),
            reference.get::<FieldRepresentation<BoxField>, TableStorage>(),
        ) {
            if selected.contains(&membership.0) {
                contributions_by_scale
                    .entry(membership.0)
                    .or_insert_with(|| contribution_snapshot(field.representation(), membership.0));
            }
        }
    }

    let mut phenomena = Vec::new();
    let mut state_snapshots = Vec::new();
    // Frustum visibility is a render-geometry concern. Accepted Phenomena and
    // Semantic State remain inspectable across the whole selected scale.
    for realization in realizations
        .values()
        .filter(|item| selected.contains(&item.scale))
    {
        if let Some(mut state) = semantic_states.get(&realization.id).cloned() {
            state.scale = realization.scale.label().to_string();
            state.spatial_extent = state.spatial_extent.map(|mut extent| {
                extent.chart_id = Some(realization.chart_id);
                extent
            });
            if let Some(phenomenon_id) = phenomenon_by_realization.get(&realization.id) {
                if let Some(name) = logical_names.get(phenomenon_id) {
                    let center = state
                        .spatial_extent
                        .as_ref()
                        .map_or([0.0; 3], |extent| extent.center);
                    let radius = state
                        .spatial_extent
                        .as_ref()
                        .map_or(0.0, |extent| extent.radius);
                    let value = match &state.value {
                        InspectableValue::Record { fields, .. } => fields.as_slice(),
                        _ => &[][..],
                    };
                    let property = |id: &str| {
                        value
                            .iter()
                            .find(|(name, _)| name == id)
                            .map(|(_, value)| value.clone())
                            .unwrap_or_else(|| vector([0.0; 3]))
                    };
                    phenomena.push(PhenomenonSnapshot {
                        id: *phenomenon_id,
                        realization_id: Some(realization.id),
                        scale: realization.scale.label().to_string(),
                        type_id: Some(cube::TYPE_ID.into()),
                        properties: vec![
                            PhenomenonPropertySnapshot {
                                id: "center".into(),
                                value: property("center"),
                            },
                            PhenomenonPropertySnapshot {
                                id: "half_extent".into(),
                                value: property("half_extent"),
                            },
                        ],
                        editable_property_ids: vec!["center".into(), "half_extent".into()],
                        creation_property_ids: vec!["center".into(), "half_extent".into()],
                        name: name.clone(),
                        kind: "Cube region".into(),
                        parent_id: None,
                        spatial_extent: Some(SpatialExtent {
                            chart_id: Some(realization.chart_id),
                            center,
                            radius,
                        }),
                        representation_targets: Vec::new(),
                    });
                }
            }
            state_snapshots.push(state);
        }
    }

    phenomena.sort_by_key(|item| item.realization_id);
    geometry_snapshots.sort_by_key(|item| item.realization_id);
    state_snapshots.sort_by_key(|item| item.realization_id);
    let field_snapshots = selected_scales
        .iter()
        .map(|scale| {
            let definition = BoxField::definition();
            FieldSnapshot {
                id: definition.id,
                scale: scale.label().to_string(),
                name: definition.name,
                representation: definition.description,
                address_type: definition.address_type,
                value_type: definition.value_type,
                entries: Vec::new(),
            }
        })
        .collect();
    let contributions = selected_scales
        .iter()
        .filter_map(|scale| contributions_by_scale.get(scale).cloned())
        .collect();

    CubeObservationProjection {
        phenomena,
        geometry: geometry_snapshots,
        fields: field_snapshots,
        contributions,
        semantic_states: state_snapshots,
    }
}

fn contribution_snapshot(field: &BoxField, scale: PocScale) -> FieldContributionSnapshot {
    FieldContributionSnapshot {
        field_id: BoxField::DEFINITION_ID.into(),
        scale: scale.label().to_string(),
        procedures: field
            .procedures()
            .iter()
            .map(|procedure| FieldProcedureSnapshot {
                id: procedure.id.clone(),
                value: InspectableValue::Record {
                    type_name: std::any::type_name::<BoxProcedure>().into(),
                    fields: vec![
                        (
                            "chart_id".into(),
                            InspectableValue::Text(procedure.chart_id.get().to_string()),
                        ),
                        (
                            "center".into(),
                            vector(
                                procedure
                                    .bounds
                                    .center()
                                    .expect("Box Field contains only valid procedures")
                                    .0,
                            ),
                        ),
                        (
                            "half_extent".into(),
                            vector(
                                procedure
                                    .bounds
                                    .half_extent()
                                    .expect("Box Field contains only valid procedures")
                                    .0,
                            ),
                        ),
                    ],
                },
                removable: true,
            })
            .collect(),
    }
}

pub(crate) fn append(
    state: &PocUniverseState,
    context: &ObservationContext,
    snapshot: &mut UniverseSnapshot,
) {
    let selected_scales = state.selected_cube_scales(context);
    let world = state.app.world();
    let residency = world.get_resource::<surface_chunks::CubeSurfaceResidency>();
    let topology = world
        .get_resource::<CubeRuntimeTopology>()
        .expect("geometry content installs runtime topology");
    let projection = observation_projection(state.app.world(), &selected_scales);
    let mut geometry = projection.geometry;
    let mut resident_charts = Vec::new();
    let mut resident_mappings = Vec::new();
    if let Some(residency) = residency {
        for patch in &residency.patches {
            let selected = selected_scales.contains(&patch.scale);
            resident_charts.push(patch.chart.clone());
            resident_mappings.push(patch.mapping.clone());
            // Resident patches contribute view geometry and chart mappings only.
            // They do not become canonical Field, Semantic State, or Phenomenon
            // observations, so the UI cannot mistake camera demand for simulation.
            if selected {
                geometry.push(patch.geometry.clone());
            }
        }
    }
    let chart_ids = geometry
        .iter()
        .map(|mesh| mesh.chart_id)
        .collect::<BTreeSet<_>>();
    let extent_chart = context
        .view_demand
        .as_ref()
        .and_then(|demand| demand.chart_anchor)
        .filter(|chart| chart_ids.contains(&Some(*chart)))
        .map(Some)
        .or_else(|| (chart_ids.len() == 1).then(|| chart_ids.first().copied().unwrap_or(None)));
    let spatial_extent = extent_chart.and_then(|chart| aggregate_extent(&geometry, chart));
    snapshot.spatial_extent = spatial_extent;
    snapshot.fields.extend(projection.fields);
    snapshot
        .field_contributions
        .extend(projection.contributions);
    snapshot.semantic_states.extend(projection.semantic_states);
    snapshot.phenomena.extend(projection.phenomena);
    snapshot.spatial_geometry.extend(geometry);
    snapshot.spatial_charts.extend(
        topology
            .charts()
            .map(|chart| usf_core::runtime::SpatialChartSnapshot {
                id: chart.id,
                scale: chart.scale.label().to_string(),
                name: chart.name.clone(),
                local_bounds: Some(usf_core::runtime::SpatialChartBoundsSnapshot {
                    center: chart
                        .local_bounds
                        .center()
                        .expect("registered geometry chart has valid bounds")
                        .0,
                    half_extent: chart
                        .local_bounds
                        .half_extent()
                        .expect("registered geometry chart has valid bounds")
                        .0,
                }),
            })
            .chain(resident_charts),
    );
    snapshot.spatial_chart_mappings.extend(resident_mappings);
}

fn aggregate_extent(
    meshes: &[SpatialGeometrySnapshot],
    chart_id: Option<usf_core::phenomenon::SpatialChartId>,
) -> Option<SpatialExtent> {
    let meshes = meshes
        .iter()
        .filter(|mesh| mesh.chart_id == chart_id)
        .collect::<Vec<_>>();
    if meshes.is_empty() {
        return None;
    }
    let bounds = Aabb3::from_points(
        meshes
            .iter()
            .flat_map(|mesh| mesh.vertices.iter().copied().map(Point3)),
    )?;
    let center = bounds.center()?.0;
    let radius = bounds.half_extent()?.magnitude();
    if !radius.is_finite() {
        return None;
    }
    Some(SpatialExtent {
        chart_id,
        center,
        radius,
    })
}
