use super::*;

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
            .get::<AcceptedSemanticState<SolidGeometry, PhenomenonId>, TableStorage>()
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

/// Build the cube projection from one ECS walk. The former path walked every
/// scale separately and then rescanned every entity to join a realization to
/// its logical Phenomenon and accepted Semantic State. In All-scales view that
/// made observation scale with `scales * entities` before those nested joins.
fn observation_projection(
    world: WorldRef<'_>,
    selected_scales: &[PocScale],
    phenomenon_relations: &[CubePhenomenonRelation],
    presentation_visible: Option<&BTreeSet<RealizationId>>,
) -> (
    Vec<PhenomenonSnapshot>,
    Vec<SpatialGeometrySnapshot>,
    Vec<FieldSnapshot>,
    Vec<FieldContributionSnapshot>,
    Vec<SemanticStateSnapshot>,
) {
    let mut logical_names = BTreeMap::new();
    let mut realizations = BTreeMap::new();
    let selected = selected_scales.iter().copied().collect::<BTreeSet<_>>();
    let mut geometry_snapshots = Vec::new();
    let mut semantic_states = BTreeMap::new();
    let mut contributions_by_scale = BTreeMap::new();
    let mut parents: BTreeMap<RealizationId, BTreeSet<PhenomenonId>> = BTreeMap::new();
    for relation in phenomenon_relations
        .iter()
        .filter(|relation| relation.kind == CubePhenomenonRelationKind::PartOf)
    {
        parents
            .entry(relation.source_realization)
            .or_default()
            .insert(relation.target);
    }

    for entity in world.entities() {
        let reference = world.entity(entity);
        if let (Some(phenomenon), Some(name)) = (
            reference.get::<Phenomenon<Cube>, TableStorage>(),
            reference.get::<CubeName, TableStorage>(),
        ) {
            logical_names.insert(phenomenon.id(), name.0.clone());
        }
        if let Some(realization) = reference.get::<CubeRealization, TableStorage>() {
            realizations.insert(realization.id, realization.clone());
            if selected.contains(&realization.scale)
                && presentation_visible.is_none_or(|visible| visible.contains(&realization.id))
            {
                if let (Some(name), Some(mesh)) = (
                    reference.get::<CubeRealizationName, TableStorage>(),
                    reference.get::<GeometryMesh, TableStorage>(),
                ) {
                    geometry_snapshots.push(SpatialGeometrySnapshot {
                        phenomenon_id: realization.phenomenon,
                        realization_id: Some(realization.id),
                        chart_id: Some(realization.chart_id),
                        scale: realization.scale.label().to_string(),
                        name: name.0.clone(),
                        vertices: mesh.vertices.clone(),
                        triangles: mesh.triangles.clone(),
                    });
                }
            }
        }
        if let (Some(subject), Some(accepted)) = (
            reference.get::<RealizationSubject, TableStorage>(),
            reference.get::<AcceptedSemanticState<SolidGeometry, PhenomenonId>, TableStorage>(),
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
                    subject: SemanticSubjectSnapshot::Phenomenon(*state.subject()),
                    spatial_extent: Some(SpatialExtent {
                        center: value.center,
                        radius: value.half_extent[0]
                            .hypot(value.half_extent[1])
                            .hypot(value.half_extent[2]),
                    }),
                    value: InspectableValue::Record {
                        type_name: std::any::type_name::<SolidGeometry>().into(),
                        fields: vec![
                            (
                                "procedure_id".into(),
                                InspectableValue::Text(value.procedure_id.clone()),
                            ),
                            ("center".into(), vector(value.center)),
                            ("half_extent".into(), vector(value.half_extent)),
                        ],
                    },
                    editable_property_ids: vec!["center".into(), "half_extent".into()],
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
            if let Some(name) = logical_names.get(&realization.phenomenon) {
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
                    id: realization.phenomenon,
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
                    name: name.clone(),
                    kind: "Cube region".into(),
                    parent_id: parents
                        .get(&realization.id)
                        .filter(|parents| parents.len() == 1)
                        .and_then(|parents| parents.first().copied()),
                    spatial_extent: Some(SpatialExtent { center, radius }),
                    representation_targets: Vec::new(),
                });
            }
            state_snapshots.push(state);
        }
    }

    phenomena.sort_by_key(|item| item.realization_id);
    geometry_snapshots.sort_by_key(|item| item.realization_id);
    state_snapshots.sort_by_key(|item| item.realization_id);
    let field_snapshots = selected_scales
        .iter()
        .map(|scale| FieldSnapshot {
            id: BoxField::DEFINITION_ID.into(),
            scale: scale.label().to_string(),
            name: "Box geometry".into(),
            representation: "Analytical box procedures".into(),
            address_type: "[f64; 3]".into(),
            value_type: "bool".into(),
            entries: Vec::new(),
        })
        .collect();
    let contributions = selected_scales
        .iter()
        .filter_map(|scale| contributions_by_scale.get(scale).cloned())
        .collect();

    (
        phenomena,
        geometry_snapshots,
        field_snapshots,
        contributions,
        state_snapshots,
    )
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
                            "phenomenon".into(),
                            InspectableValue::PhenomenonRef(procedure.phenomenon_id),
                        ),
                        ("center".into(), vector(procedure.center)),
                        ("half_extent".into(), vector(procedure.half_extent)),
                    ],
                },
            })
            .collect(),
    }
}

fn relation_snapshots(
    phenomenon_relations: &[CubePhenomenonRelation],
) -> Vec<PhenomenonRelationSnapshot> {
    phenomenon_relations
        .iter()
        .map(|relation| PhenomenonRelationSnapshot {
            kind: relation.kind.as_str().into(),
            source: relation.source,
            target: relation.target,
            source_realization: Some(relation.source_realization),
            target_realization: Some(relation.target_realization),
            source_scale: relation.source_scale.label().to_string(),
            target_scale: relation.target_scale.label().to_string(),
        })
        .collect()
}

fn spatial_chart_mapping_snapshots(
    mappings: &[CubeSpatialChartMapping],
) -> Vec<SpatialChartMappingSnapshot> {
    mappings
        .iter()
        .map(|mapping| SpatialChartMappingSnapshot {
            source: mapping.source,
            target: mapping.target,
            source_units_in_target: mapping.source_units_in_target,
            source_region_center: Some(mapping.source_region_in_target.center_in_target),
            source_region_half_extent: Some(mapping.source_region_in_target.half_extent_in_target),
            source_basis_in_target: Some(mapping.source_region_in_target.basis_in_target),
        })
        .collect()
}

pub(crate) fn snapshot(state: &PocUniverseState, context: &ObservationContext) -> UniverseSnapshot {
    let selected_scales = state.selected_geometry_scales(context);
    let scale = state.selected_geometry_scale(context);
    let world = state.app.world();
    let presentation_visible = world
        .get_resource::<CubePresentationState>()
        .and_then(|streaming| streaming.presentation_visible.as_deref());
    let topology = world
        .get_resource::<CubeRuntimeTopology>()
        .expect("geometry content installs runtime topology");
    let (phenomena, geometry, fields, field_contributions, semantic_states) =
        observation_projection(
            state.app.world(),
            &selected_scales,
            topology.phenomenon_relations(),
            presentation_visible,
        );
    let spatial_extent = aggregate_extent(&geometry);
    let scale_domains = &state.definition.content().scale_domains;
    let scales = scale_domains
        .iter()
        .map(|item| item.scale.label().to_string())
        .collect();
    UniverseSnapshot {
        seed: state.seed,
        update_count: state.update_count,
        status: format!("{} · geometry", state.geometry_content().name()),
        scales,
        scale_contexts: scale_domains
            .iter()
            .map(|item| {
                let mapping = item.spacetime;
                ScaleObservationContext {
                    scale: item.scale.label().to_string(),
                    parent_scale: item.parent.map(|parent| parent.label().to_string()),
                    canonical_epoch: mapping.canonical_epoch,
                    local_epoch: mapping.local_time(mapping.canonical_epoch).unwrap_or(0.0),
                    local_time_rate: mapping.local_time_rate_at(mapping.canonical_epoch),
                    local_time_rate_acceleration: mapping.local_time_rate_acceleration,
                    clock_unit_scale: mapping.clock_unit_scale,
                    semantic_time_rate: mapping.semantic_time_rate,
                    canonical_length_per_local_unit: mapping.spatial_unit,
                    coordinate_origin: None,
                    coordinate_frame: format!("scale-{}", item.scale.label()),
                    spatial_unit: format!("10^{} m", item.scale.label()),
                    time_unit: mapping.time_unit_name.into(),
                    canonical_spatial_unit: "m".into(),
                    canonical_time_unit: "s".into(),
                }
            })
            .collect(),
        selected_scale: scale.map(|scale| scale.label().to_string()),
        spatial_extent,
        fields,
        field_contributions,
        semantic_states,
        mechanism_states: Vec::new(),
        phenomena,
        spatial_geometry: geometry,
        phenomenon_relations: relation_snapshots(topology.phenomenon_relations()),
        spatial_charts: topology
            .chart_definitions()
            .map(|chart| usf_core::runtime::SpatialChartSnapshot {
                id: chart.id,
                scale: chart.scale.label().to_string(),
                name: chart.name.clone(),
                local_bounds: Some(usf_core::runtime::SpatialChartBoundsSnapshot {
                    center: chart.local_center,
                    half_extent: chart.local_half_extent,
                }),
            })
            .collect(),
        spatial_chart_mappings: spatial_chart_mapping_snapshots(topology.spatial_chart_mappings()),
        trajectories: Vec::new(),
    }
}

fn aggregate_extent(meshes: &[SpatialGeometrySnapshot]) -> Option<SpatialExtent> {
    if meshes.is_empty() {
        return None;
    }
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for point in meshes.iter().flat_map(|mesh| mesh.vertices.iter()) {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(point[axis]);
            maximum[axis] = maximum[axis].max(point[axis]);
        }
    }
    let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let radius = (0..3)
        .map(|axis| (maximum[axis] - center[axis]).powi(2))
        .sum::<f64>()
        .sqrt();
    Some(SpatialExtent { center, radius })
}
