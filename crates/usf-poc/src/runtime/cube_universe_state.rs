//! Runtime host for the POC's geometry-only cube compositions.
//!
//! This path deliberately uses the same USF App, ECS, and observation
//! contracts as the gravity content, while installing no gravity machinery.
use std::collections::{BTreeSet, VecDeque};

#[path = "cube_generation.rs"]
mod generation;
use generation::{initial_generation_frontier, GenerationTask};

use usf_app::App;
use usf_core::{
    definition::DefinitionInventory,
    field::{Field, FieldId, FieldInstance},
    phenomenon::{PhenomenonId, RealizationId},
    runtime::{
        FieldContributionSnapshot, FieldProcedureSnapshot, FieldSnapshot, InspectableValue,
        ObservationContext, PhenomenonPropertySnapshot, PhenomenonRelationSnapshot,
        PhenomenonSnapshot, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome, RuntimeError,
        ScaleObservationContext, ScaleSelection, SemanticStateSnapshot, SemanticSubjectSnapshot,
        SpatialChartMappingSnapshot, SpatialExtent, SpatialGeometrySnapshot, UniverseSnapshot,
    },
    Classifier, UniverseState,
};
use usf_ecs::{
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
    TableStorage, WorldRef,
};

use crate::usf_content::{
    classifiers::boxes::BoxClassifier,
    fields::boxes::{BoxField, BoxProcedure},
    phenomena::cube::{
        self, Cube, CubeName, CubeRealization, CubeRealizationName, GeometryMesh,
        RealizationSubject,
    },
    semantic_states::solid_geometry::{self, SolidGeometry},
    universes::{
        cubes::{CubePartOfRelation, CubeSpatialChartMapping, CubeUniverseDefinition},
        poc::{PocScale, PocScaleMembership},
    },
};

pub struct CubeUniverseState {
    seed: u64,
    definition: CubeUniverseDefinition,
    app: App,
    part_of: Vec<CubePartOfRelation>,
    spatial_chart_mappings: Vec<CubeSpatialChartMapping>,
    update_count: u64,
    next_phenomenon_id: u64,
    next_realization_id: u64,
    generation_frontier: VecDeque<GenerationTask>,
    generation_expandable: BTreeSet<RealizationId>,
    generated_realizations: BTreeSet<RealizationId>,
}

impl CubeUniverseState {
    pub fn new(seed: u64, definition: CubeUniverseDefinition) -> Self {
        definition
            .validate()
            .expect("authored cube composition is valid");
        let next_phenomenon_id = definition
            .realizations
            .iter()
            .map(|item| item.phenomenon.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let part_of = definition.part_of.clone();
        let spatial_chart_mappings = definition.spatial_chart_mappings.clone();
        let next_realization_id = definition
            .realizations
            .iter()
            .map(|item| item.id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let generation_frontier = initial_generation_frontier(&definition);
        let generation_expandable = generation_frontier.iter().map(|task| task.parent).collect();
        let app = install(&definition, seed);
        Self {
            seed,
            definition,
            app,
            part_of,
            spatial_chart_mappings,
            update_count: 0,
            next_phenomenon_id,
            next_realization_id,
            generation_frontier,
            generation_expandable,
            generated_realizations: BTreeSet::new(),
        }
    }

    fn restart(&mut self) {
        self.app = install(&self.definition, self.seed);
        self.part_of.clone_from(&self.definition.part_of);
        self.spatial_chart_mappings
            .clone_from(&self.definition.spatial_chart_mappings);
        self.update_count = 0;
        self.next_phenomenon_id = self
            .definition
            .realizations
            .iter()
            .map(|item| item.phenomenon.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.next_realization_id = self
            .definition
            .realizations
            .iter()
            .map(|item| item.id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.generation_frontier = initial_generation_frontier(&self.definition);
        self.generation_expandable = self
            .generation_frontier
            .iter()
            .map(|task| task.parent)
            .collect();
        self.generated_realizations.clear();
    }

    fn selected_scale(&self, context: &ObservationContext) -> Option<PocScale> {
        match &context.scale {
            ScaleSelection::All => None,
            ScaleSelection::Specific(label) => label
                .parse::<i32>()
                .ok()
                .map(PocScale::new)
                .filter(|scale| {
                    self.definition
                        .scales
                        .iter()
                        .any(|entry| entry.scale == *scale)
                })
                .or_else(|| self.definition.scales.first().map(|entry| entry.scale)),
            ScaleSelection::Default => self.definition.scales.first().map(|entry| entry.scale),
        }
    }

    fn selected_scales(&self, context: &ObservationContext) -> Vec<PocScale> {
        match &context.scale {
            ScaleSelection::All => self
                .definition
                .scales
                .iter()
                .map(|entry| entry.scale)
                .collect(),
            ScaleSelection::Default | ScaleSelection::Specific(_) => {
                self.selected_scale(context).into_iter().collect()
            }
        }
    }

    fn sample_box_field(
        &self,
        scale: PocScale,
        address: [f64; 3],
    ) -> Result<Option<bool>, RuntimeError> {
        let field = field_instance(self.app.world(), scale).ok_or_else(|| {
            RuntimeError(format!(
                "Box Field is unavailable at scale {}",
                scale.label()
            ))
        })?;
        field
            .sample(&address)
            .map_err(|error| RuntimeError(format!("Box Field sampling failed: {error:?}")))
    }

    fn set_geometry_property(
        &mut self,
        id: PhenomenonId,
        scale: PocScale,
        property_id: &str,
        value: InspectableValue,
    ) -> Result<(), RuntimeError> {
        let matches = self
            .app
            .world()
            .entities()
            .filter_map(|entity| {
                self.app
                    .world()
                    .entity(entity)
                    .get::<CubeRealization, TableStorage>()
                    .filter(|item| item.phenomenon == id && item.scale == scale)
                    .map(|item| item.id)
            })
            .take(2)
            .collect::<Vec<_>>();
        let realization_id = match matches.as_slice() {
            [id] => *id,
            [] => {
                return Err(RuntimeError(format!(
                    "unknown geometry Phenomenon {}",
                    id.get()
                )))
            }
            _ => {
                return Err(RuntimeError(format!(
                "Phenomenon {} has multiple realizations at scale {}; target one by realization ID",
                id.get(),
                scale.label()
            )))
            }
        };
        self.set_geometry_property_for_realization(realization_id, id, scale, property_id, value)
    }

    fn set_geometry_property_for_realization(
        &mut self,
        realization_id: RealizationId,
        id: PhenomenonId,
        scale: PocScale,
        property_id: &str,
        value: InspectableValue,
    ) -> Result<(), RuntimeError> {
        let field = field_instance(self.app.world(), scale).ok_or_else(|| {
            RuntimeError(format!(
                "Box Field is unavailable at scale {}",
                scale.label()
            ))
        })?;
        let realization_entity =
            realization_entity(&self.app.world(), realization_id).ok_or_else(|| {
                RuntimeError(format!(
                    "unknown geometry realization {}",
                    realization_id.get()
                ))
            })?;
        let realization = self
            .app
            .world()
            .entity(realization_entity)
            .get::<CubeRealization, TableStorage>()
            .expect("realization entity was resolved")
            .clone();
        if realization.phenomenon != id || realization.scale != scale {
            return Err(RuntimeError(
                "geometry realization identity mismatch".into(),
            ));
        }
        let mut procedures = field.procedures().cloned().collect::<Vec<_>>();
        let procedure = procedures
            .iter_mut()
            .find(|procedure| procedure.id == realization.procedure_id)
            .ok_or_else(|| {
                RuntimeError(format!(
                    "unknown geometry Phenomenon {} at scale {}",
                    id.get(),
                    scale.label()
                ))
            })?;
        let vector = match value {
            InspectableValue::Vector(values)
                if values.len() == 3 && values.iter().all(|v| v.is_finite()) =>
            {
                [values[0], values[1], values[2]]
            }
            _ => {
                return Err(RuntimeError(
                    "geometry properties require a finite 3D vector".into(),
                ))
            }
        };
        match property_id {
            "center" => procedure.center = vector,
            "half_extent" if vector.iter().all(|value| *value > 0.0) => {
                procedure.half_extent = vector
            }
            "half_extent" => return Err(RuntimeError("box half extents must be positive".into())),
            _ => {
                return Err(RuntimeError(format!(
                    "unsupported geometry property `{property_id}`"
                )))
            }
        }
        let changed_procedure = procedure.clone();
        let next_field = BoxField::new(procedures.clone())
            .map_err(|error| RuntimeError(format!("box edit rejected: {error:?}")))?;
        let next_semantic = classify(&changed_procedure);
        let (vertices, triangles) = changed_procedure.mesh();
        self.invalidate_generated_descendants(realization_id)?;
        let field_entity = field_entity(&self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field representation changed during edit".into()))?;
        let semantic_entity =
            semantic_entity(&self.app.world(), realization_id).ok_or_else(|| {
                RuntimeError(format!(
                    "geometry Semantic State for realization {} disappeared",
                    realization_id.get()
                ))
            })?;

        let mut world = self.app.world_mut();
        *world
            .entity_mut(field_entity)
            .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
            .expect("preflight found Box Field") = FieldRepresentation::new(FieldInstance::new(
            FieldId::new(BoxField::DEFINITION_ID),
            next_field,
        ));
        *world
            .entity_mut(realization_entity)
            .get_mut::<GeometryMesh, TableStorage>()
            .expect("preflight found geometry mesh") = GeometryMesh {
            vertices,
            triangles,
        };
        *world
            .entity_mut(semantic_entity)
            .get_mut::<AcceptedSemanticState<SolidGeometry, PhenomenonId>, TableStorage>()
            .expect("preflight found accepted geometry Semantic State")
            .state_mut()
            .state_mut() = next_semantic;
        Ok(())
    }
}

fn install(definition: &CubeUniverseDefinition, seed: u64) -> App {
    let mut app = App::new();
    app.world_mut().insert_resource(seed);
    let mut logical_phenomena = definition
        .realizations
        .iter()
        .map(|item| item.phenomenon)
        .collect::<Vec<_>>();
    logical_phenomena.sort_unstable();
    logical_phenomena.dedup();
    for id in logical_phenomena {
        let name = definition
            .realizations
            .iter()
            .find(|realization| realization.phenomenon == id)
            .map(|realization| realization.name.clone())
            .unwrap_or_else(|| format!("Cube {}", id.get()));
        app.world_mut()
            .spawn((Phenomenon::<Cube>::new(id), CubeName(name)));
    }
    for scale in &definition.scales {
        let procedures = definition
            .realizations
            .iter()
            .filter(|item| item.scale == scale.scale)
            .map(|item| item.procedure.clone())
            .collect::<Vec<_>>();
        for item in definition
            .realizations
            .iter()
            .filter(|item| item.scale == scale.scale)
        {
            let accepted = classify(&item.procedure);
            let state = solid_geometry::instance(
                item.phenomenon,
                item.id,
                scale.scale.label(),
                accepted.clone(),
            );
            let (name, mesh) = cube::manifestation(item.phenomenon, item.name.clone(), &accepted);
            app.world_mut().spawn((
                CubeRealization {
                    id: item.id,
                    phenomenon: item.phenomenon,
                    scale: scale.scale,
                    procedure_id: item.procedure.id.clone(),
                },
                name,
                mesh,
            ));
            app.world_mut().spawn((
                RealizationSubject(item.id),
                AcceptedSemanticState::new(state),
            ));
        }
        let field = BoxField::new(procedures).expect("validated Box Field procedures");
        app.world_mut().spawn((
            PocScaleMembership(scale.scale),
            FieldRepresentation::new(FieldInstance::new(
                FieldId::new(BoxField::DEFINITION_ID),
                field,
            )),
        ));
    }
    app
}

fn classify(procedure: &BoxProcedure) -> SolidGeometry {
    BoxClassifier.classify(procedure)
}

fn belongs_to_scale(entity: &usf_ecs::EntityRef<'_>, scale: PocScale) -> bool {
    entity
        .get::<CubeRealization, TableStorage>()
        .is_some_and(|realization| realization.scale == scale)
        || entity
            .get::<PocScaleMembership, TableStorage>()
            .is_some_and(|membership| membership.0 == scale)
}

fn field_entity(world: &WorldRef<'_>, scale: PocScale) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        let reference = world.entity(*entity);
        belongs_to_scale(&reference, scale)
            && reference
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_some()
    })
}

fn field_instance(world: WorldRef<'_>, scale: PocScale) -> Option<BoxField> {
    let entity = field_entity(&world, scale)?;
    world
        .entity(entity)
        .get::<FieldRepresentation<BoxField>, TableStorage>()
        .map(|field| field.representation().clone())
}

fn realization_entity(world: &WorldRef<'_>, id: RealizationId) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        world
            .entity(*entity)
            .get::<CubeRealization, TableStorage>()
            .is_some_and(|realization| realization.id == id)
    })
}

fn logical_phenomenon_entity(world: &WorldRef<'_>, id: PhenomenonId) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        world
            .entity(*entity)
            .get::<Phenomenon<Cube>, TableStorage>()
            .is_some_and(|phenomenon| phenomenon.id() == id)
    })
}

fn semantic_entity(world: &WorldRef<'_>, id: RealizationId) -> Option<usf_ecs::Entity> {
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

fn states_for_scale(world: WorldRef<'_>, scale: PocScale) -> Vec<SemanticStateSnapshot> {
    world
        .entities()
        .filter_map(|entity| {
            let reference = world.entity(entity);
            let realization_id = reference.get::<RealizationSubject, TableStorage>()?.0;
            let realization = realization_entity(&world, realization_id)?;
            if !belongs_to_scale(&world.entity(realization), scale) {
                return None;
            }
            let accepted = reference
                .get::<AcceptedSemanticState<SolidGeometry, PhenomenonId>, TableStorage>()?;
            let state = accepted.state();
            let value = state.state();
            Some(SemanticStateSnapshot {
                id: state.id().clone(),
                definition_id: solid_geometry::DEFINITION_ID.into(),
                scale: scale.label().to_string(),
                realization_id: Some(realization_id),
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
            })
        })
        .collect()
}

fn phenomena_for_scale(
    world: WorldRef<'_>,
    scale: PocScale,
    part_of: &[CubePartOfRelation],
) -> Vec<PhenomenonSnapshot> {
    let mut result = world
        .entities()
        .filter_map(|entity| {
            let reference = world.entity(entity);
            let realization = reference.get::<CubeRealization, TableStorage>()?;
            if realization.scale != scale {
                return None;
            }
            let logical_entity = logical_phenomenon_entity(&world, realization.phenomenon)?;
            let logical = world.entity(logical_entity);
            let name = logical.get::<CubeName, TableStorage>()?;
            let semantic_entity_id = semantic_entity(&world, realization.id)?;
            let semantic_ref = world.entity(semantic_entity_id);
            let semantic = semantic_ref
                .get::<AcceptedSemanticState<SolidGeometry, PhenomenonId>, TableStorage>()?;
            let accepted = semantic;
            let state = accepted.state().state();
            Some(PhenomenonSnapshot {
                id: realization.phenomenon,
                realization_id: Some(realization.id),
                scale: scale.label().to_string(),
                type_id: Some(cube::TYPE_ID.into()),
                properties: vec![
                    PhenomenonPropertySnapshot {
                        id: "center".into(),
                        value: vector(state.center),
                    },
                    PhenomenonPropertySnapshot {
                        id: "half_extent".into(),
                        value: vector(state.half_extent),
                    },
                ],
                name: name.0.clone(),
                kind: "Cube region".into(),
                parent_id: part_of
                    .iter()
                    .find(|relation| {
                        relation.source == realization.phenomenon && relation.source_scale == scale
                    })
                    .map(|relation| relation.target),
                spatial_extent: Some(SpatialExtent {
                    center: state.center,
                    radius: state.half_extent[0]
                        .hypot(state.half_extent[1])
                        .hypot(state.half_extent[2]),
                }),
                representation_targets: Vec::new(),
            })
        })
        .collect::<Vec<_>>();
    result.sort_by_key(|item| item.realization_id);
    result
}

fn geometry_for_scale(world: WorldRef<'_>, scale: PocScale) -> Vec<SpatialGeometrySnapshot> {
    let mut result = world
        .entities()
        .filter_map(|entity| {
            let reference = world.entity(entity);
            let realization = reference.get::<CubeRealization, TableStorage>()?;
            if realization.scale != scale {
                return None;
            }
            let name = reference.get::<CubeRealizationName, TableStorage>()?;
            let mesh = reference.get::<GeometryMesh, TableStorage>()?;
            Some(SpatialGeometrySnapshot {
                phenomenon_id: realization.phenomenon,
                realization_id: Some(realization.id),
                scale: scale.label().to_string(),
                name: name.0.clone(),
                vertices: mesh.vertices.clone(),
                triangles: mesh.triangles.clone(),
            })
        })
        .collect::<Vec<_>>();
    result.sort_by_key(|mesh| mesh.realization_id);
    result
}

fn field_snapshots(scale: PocScale) -> FieldSnapshot {
    FieldSnapshot {
        id: BoxField::DEFINITION_ID.into(),
        scale: scale.label().to_string(),
        name: "Box geometry".into(),
        representation: "Analytical box procedures".into(),
        address_type: "[f64; 3]".into(),
        value_type: "bool".into(),
        entries: Vec::new(),
    }
}

fn contribution_snapshot(field: &BoxField, scale: PocScale) -> FieldContributionSnapshot {
    FieldContributionSnapshot {
        field_id: BoxField::DEFINITION_ID.into(),
        scale: scale.label().to_string(),
        procedures: field
            .procedures()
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

fn relation_snapshots(part_of: &[CubePartOfRelation]) -> Vec<PhenomenonRelationSnapshot> {
    part_of
        .iter()
        .map(|relation| PhenomenonRelationSnapshot {
            kind: "part-of".into(),
            source: relation.source,
            target: relation.target,
            source_scale: relation.source_scale.label().to_string(),
            target_scale: relation.target_scale.label().to_string(),
            source_region_center: None,
            source_region_half_extent: None,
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
            source_region_center: Some(mapping.source_region_in_target.center_in_target),
            source_region_half_extent: Some(mapping.source_region_in_target.half_extent_in_target),
            source_basis_in_target: Some(mapping.source_region_in_target.basis_in_target),
        })
        .collect()
}

impl RuntimeAccess for CubeUniverseState {
    fn definition_inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![cube::definition()],
            fields: vec![BoxField::definition()],
            kernels: Vec::new(),
            classifiers: vec![BoxClassifier::definition()],
            semantic_states: vec![solid_geometry::definition()],
        }
    }

    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot {
        let selected_scales = self.selected_scales(context);
        let scale = self.selected_scale(context);
        let phenomena = selected_scales
            .iter()
            .flat_map(|&scale| phenomena_for_scale(self.app.world(), scale, &self.part_of))
            .collect::<Vec<_>>();
        let geometry = selected_scales
            .iter()
            .flat_map(|&scale| geometry_for_scale(self.app.world(), scale))
            .collect::<Vec<_>>();
        let fields = selected_scales
            .iter()
            .map(|&scale| field_snapshots(scale))
            .collect::<Vec<_>>();
        let field_contributions = selected_scales
            .iter()
            .filter_map(|&scale| {
                field_instance(self.app.world(), scale)
                    .map(|field| contribution_snapshot(&field, scale))
            })
            .collect::<Vec<_>>();
        let semantic_states = selected_scales
            .iter()
            .flat_map(|&scale| states_for_scale(self.app.world(), scale))
            .collect::<Vec<_>>();
        let spatial_extent = aggregate_extent(&geometry);
        let scales = self
            .definition
            .scales
            .iter()
            .map(|item| item.scale.label().to_string())
            .collect();
        UniverseSnapshot {
            seed: self.seed,
            update_count: self.update_count,
            status: format!("{} · geometry only", self.definition.name()),
            scales,
            scale_contexts: self
                .definition
                .scales
                .iter()
                .map(|item| {
                    let spatial_unit = 10_f64.powi(item.scale.label());
                    ScaleObservationContext {
                        scale: item.scale.label().to_string(),
                        parent_scale: item.parent.map(|parent| parent.label().to_string()),
                        canonical_epoch: 0.0,
                        local_epoch: 0.0,
                        local_time_rate: 1.0,
                        local_time_rate_acceleration: 0.0,
                        clock_unit_scale: 1.0,
                        semantic_time_rate: 1.0,
                        canonical_length_per_local_unit: spatial_unit,
                        coordinate_origin: None,
                        coordinate_frame: format!("scale-{}", item.scale.label()),
                        spatial_unit: format!("10^{} m", item.scale.label()),
                        time_unit: "s".into(),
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
            phenomenon_relations: relation_snapshots(&self.part_of),
            spatial_chart_mappings: spatial_chart_mapping_snapshots(&self.spatial_chart_mappings),
            trajectories: Vec::new(),
        }
    }

    fn sample_field(
        &self,
        field_id: &str,
        scale: &str,
        location: &[f64],
    ) -> Result<Option<InspectableValue>, RuntimeError> {
        if field_id != BoxField::DEFINITION_ID {
            return Err(RuntimeError(format!("unknown Field `{field_id}`")));
        }
        if location.len() != 3 || !location.iter().all(|value| value.is_finite()) {
            return Err(RuntimeError(
                "Field address must be a finite 3D position".into(),
            ));
        }
        let scale = parse_scale(&self.definition, scale)?;
        self.sample_box_field(scale, [location[0], location[1], location[2]])
            .map(|sample| {
                sample.map(|value| InspectableValue::Scalar(if value { 1.0 } else { 0.0 }))
            })
    }

    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError> {
        match command {
            RuntimeCommand::SetPhenomenonProperty { phenomenon_id, realization_id, scale, property_id, value } => {
                let scale = parse_scale(&self.definition, &scale)?;
                if let Some(realization_id) = realization_id {
                    self.set_geometry_property_for_realization(
                        realization_id,
                        phenomenon_id,
                        scale,
                        &property_id,
                        value,
                    )?;
                } else {
                    self.set_geometry_property(phenomenon_id, scale, &property_id, value)?;
                }
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
                self.remove_phenomenon(phenomenon_id)?;
                self.part_of.retain(|relation| relation.source != phenomenon_id && relation.target != phenomenon_id);
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::RemoveFieldContribution { field_id, scale, procedure_id } => {
                if field_id != BoxField::DEFINITION_ID { return Err(RuntimeError(format!("unknown Field `{field_id}`"))); }
                let scale = parse_scale(&self.definition, &scale)?;
                let field = field_instance(self.app.world(), scale).ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
                let id = field.procedures().find(|procedure| procedure.id == procedure_id)
                    .and_then(|_| self.app.world().entities().find_map(|entity| {
                        self.app.world().entity(entity)
                            .get::<CubeRealization, TableStorage>()
                            .filter(|item| item.scale == scale && item.procedure_id == procedure_id)
                            .map(|item| item.id)
                    }))
                    .ok_or_else(|| RuntimeError(format!("unknown Box procedure `{procedure_id}`")))?;
                self.remove_realization(id)?;
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::CreatePhenomenon { type_id, scale, properties } => {
                if type_id != cube::TYPE_ID { return Err(RuntimeError(format!("unknown Phenomenon type `{type_id}`"))); }
                let scale = parse_scale(&self.definition, &scale)?;
                let mut center = [0.0; 3];
                let mut half_extent = [0.5; 3];
                let mut name = "Cube region".to_owned();
                for property in properties {
                    match (property.id.as_str(), property.value) {
                        ("center", InspectableValue::Vector(values)) if values.len() == 3 && values.iter().all(|v| v.is_finite()) => center = [values[0], values[1], values[2]],
                        ("half_extent", InspectableValue::Vector(values)) if values.len() == 3 && values.iter().all(|v| v.is_finite() && *v > 0.0) => half_extent = [values[0], values[1], values[2]],
                        ("name", InspectableValue::Text(value)) if !value.trim().is_empty() => name = value,
                        (id, _) => return Err(RuntimeError(format!("invalid cube property `{id}`"))),
                    }
                }
                let id = PhenomenonId::new(self.next_phenomenon_id);
                self.next_phenomenon_id = self.next_phenomenon_id.checked_add(1)
                    .ok_or_else(|| RuntimeError("Phenomenon ID space exhausted".into()))?;
                self.add_realization(id, scale, name, center, half_extent)?;
                Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
            }
            RuntimeCommand::SetSemanticStateValue { .. } => Err(RuntimeError("edit the scale-local geometry properties; accepted Semantic State is derived from the Box Field procedure".into())),
            RuntimeCommand::SetFieldValue { .. } | RuntimeCommand::DuplicateSequenceItem { .. }
            | RuntimeCommand::ReplacePhenomenonRepresentation { .. } => Err(RuntimeError("operation is not defined by the cube content".into())),
        }
    }
}

impl CubeUniverseState {
    fn remove_realization(&mut self, id: RealizationId) -> Result<(), RuntimeError> {
        let generated_children = self
            .spatial_chart_mappings
            .iter()
            .filter(|mapping| {
                mapping.target == id && self.generated_realizations.contains(&mapping.source)
            })
            .filter_map(|mapping| {
                realization_entity(&self.app.world(), mapping.source).and_then(|entity| {
                    self.app
                        .world()
                        .entity(entity)
                        .get::<CubeRealization, TableStorage>()
                        .map(|child| (child.id, child.phenomenon))
                })
            })
            .collect::<Vec<_>>();
        for (child_id, child_phenomenon) in generated_children {
            self.remove_realization(child_id)?;
            self.part_of.retain(|relation| {
                relation.source != child_phenomenon && relation.target != child_phenomenon
            });
            self.remove_logical_phenomenon_if_unrealized(child_phenomenon);
        }
        let entity = realization_entity(&self.app.world(), id)
            .ok_or_else(|| RuntimeError(format!("unknown realization {}", id.get())))?;
        let realization = self
            .app
            .world()
            .entity(entity)
            .get::<CubeRealization, TableStorage>()
            .expect("realization entity was resolved")
            .clone();
        let field_entity = field_entity(&self.app.world(), realization.scale)
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let field =
            field_instance(self.app.world(), realization.scale).expect("field entity resolved");
        let procedure_id = realization.procedure_id;
        let procedures = field
            .procedures()
            .filter(|procedure| procedure.id != procedure_id)
            .cloned()
            .collect::<Vec<_>>();
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
        let semantic = semantic_entity(&self.app.world(), id);
        let mut world = self.app.world_mut();
        *world
            .entity_mut(field_entity)
            .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
            .expect("preflight found Box Field") = FieldRepresentation::new(FieldInstance::new(
            FieldId::new(BoxField::DEFINITION_ID),
            next_field,
        ));
        world.despawn(entity);
        if let Some(semantic) = semantic {
            world.despawn(semantic);
        }
        drop(world);
        self.spatial_chart_mappings
            .retain(|mapping| mapping.source != id && mapping.target != id);
        self.part_of.retain(|relation| {
            !(relation.source == realization.phenomenon
                && relation.source_scale == realization.scale)
                && !(relation.target == realization.phenomenon
                    && relation.target_scale == realization.scale)
        });
        self.generated_realizations.remove(&id);
        self.generation_expandable.remove(&id);
        self.generation_frontier.retain(|task| task.parent != id);
        Ok(())
    }

    fn invalidate_generated_descendants(
        &mut self,
        parent: RealizationId,
    ) -> Result<(), RuntimeError> {
        let children = self
            .spatial_chart_mappings
            .iter()
            .filter(|mapping| {
                mapping.target == parent && self.generated_realizations.contains(&mapping.source)
            })
            .filter_map(|mapping| {
                realization_entity(&self.app.world(), mapping.source).and_then(|entity| {
                    self.app
                        .world()
                        .entity(entity)
                        .get::<CubeRealization, TableStorage>()
                        .map(|child| (child.id, child.phenomenon))
                })
            })
            .collect::<Vec<_>>();
        for (child_id, child_phenomenon) in children {
            self.remove_realization(child_id)?;
            self.part_of.retain(|relation| {
                relation.source != child_phenomenon && relation.target != child_phenomenon
            });
            self.remove_logical_phenomenon_if_unrealized(child_phenomenon);
        }
        if self.generation_expandable.contains(&parent) {
            let start_scale = self.definition.generation.current_scale.label()
                + self.definition.generation.generation_depth as i32;
            let parent_entity = realization_entity(&self.app.world(), parent)
                .ok_or_else(|| RuntimeError("generation parent disappeared".into()))?;
            let parent_scale = self
                .app
                .world()
                .entity(parent_entity)
                .get::<CubeRealization, TableStorage>()
                .expect("resolved realization entity has its component")
                .scale
                .label();
            let depth = usize::try_from(start_scale - parent_scale)
                .map_err(|_| RuntimeError("generation parent is finer than its root".into()))?;
            self.generation_frontier
                .retain(|task| task.parent != parent);
            if depth < self.definition.generation.generation_depth
                && self.generation_frontier.len() < self.definition.generation.max_frontier
            {
                self.generation_frontier
                    .push_front(GenerationTask { parent, depth });
            }
        }
        Ok(())
    }

    fn remove_logical_phenomenon_if_unrealized(&mut self, id: PhenomenonId) {
        let still_realized = self.app.world().entities().any(|entity| {
            self.app
                .world()
                .entity(entity)
                .get::<CubeRealization, TableStorage>()
                .is_some_and(|realization| realization.phenomenon == id)
        });
        if !still_realized {
            if let Some(entity) = logical_phenomenon_entity(&self.app.world(), id) {
                self.app.world_mut().despawn(entity);
            }
        }
    }

    fn remove_phenomenon(&mut self, id: PhenomenonId) -> Result<(), RuntimeError> {
        let realization_ids = self
            .app
            .world()
            .entities()
            .filter_map(|entity| {
                self.app
                    .world()
                    .entity(entity)
                    .get::<CubeRealization, TableStorage>()
                    .filter(|realization| realization.phenomenon == id)
                    .map(|realization| realization.id)
            })
            .collect::<Vec<_>>();
        for realization_id in realization_ids {
            self.remove_realization(realization_id)?;
        }
        if let Some(entity) = logical_phenomenon_entity(&self.app.world(), id) {
            self.app.world_mut().despawn(entity);
        }
        Ok(())
    }

    fn add_realization(
        &mut self,
        id: PhenomenonId,
        scale: PocScale,
        name: String,
        center: [f64; 3],
        half_extent: [f64; 3],
    ) -> Result<(), RuntimeError> {
        let realization_id = RealizationId::new(self.next_realization_id);
        self.next_realization_id = self
            .next_realization_id
            .checked_add(1)
            .ok_or_else(|| RuntimeError("realization ID space exhausted".into()))?;
        self.add_realization_with_id(id, realization_id, scale, name, center, half_extent)
    }

    fn add_realization_with_id(
        &mut self,
        id: PhenomenonId,
        realization_id: RealizationId,
        scale: PocScale,
        name: String,
        center: [f64; 3],
        half_extent: [f64; 3],
    ) -> Result<(), RuntimeError> {
        let field_entity = field_entity(&self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let field = field_instance(self.app.world(), scale).expect("field entity resolved");
        let mut procedures = field.procedures().cloned().collect::<Vec<_>>();
        let procedure = BoxProcedure {
            id: format!("cube-realization-{}", realization_id.get()),
            phenomenon_id: id,
            center,
            half_extent,
        };
        let procedure_id = procedure.id.clone();
        let next_state = classify(&procedure);
        procedures.push(procedure);
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
        let state = solid_geometry::instance(id, realization_id, scale.label(), next_state.clone());
        let (geometry_name, mesh) = cube::manifestation(id, name.clone(), &next_state);
        let realization = CubeRealization {
            id: realization_id,
            phenomenon: id,
            scale,
            procedure_id,
        };
        let spawn_logical = logical_phenomenon_entity(&self.app.world(), id).is_none();
        let mut world = self.app.world_mut();
        *world
            .entity_mut(field_entity)
            .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
            .expect("preflight found Box Field") = FieldRepresentation::new(FieldInstance::new(
            FieldId::new(BoxField::DEFINITION_ID),
            next_field,
        ));
        if spawn_logical {
            world.spawn((Phenomenon::<Cube>::new(id), CubeName(name)));
        }
        world.spawn((realization, geometry_name, mesh));
        world.spawn((
            RealizationSubject(realization_id),
            AcceptedSemanticState::new(state),
        ));
        drop(world);
        self.spatial_chart_mappings
            .retain(|mapping| mapping.source != realization_id && mapping.target != realization_id);
        Ok(())
    }
}

fn parse_scale(definition: &CubeUniverseDefinition, label: &str) -> Result<PocScale, RuntimeError> {
    let scale = label
        .parse::<i32>()
        .map(PocScale::new)
        .map_err(|_| RuntimeError(format!("invalid scale `{label}`")))?;
    if scale.label() < definition.generation.current_scale.label() {
        return Err(RuntimeError(format!(
            "scale `{label}` is finer than the configured current-scale floor {}",
            definition.generation.current_scale.label()
        )));
    }
    definition
        .scales
        .iter()
        .any(|entry| entry.scale == scale)
        .then_some(scale)
        .ok_or_else(|| RuntimeError(format!("scale `{label}` is not installed")))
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

impl UniverseState for CubeUniverseState {
    type Error = RuntimeError;

    fn step(&mut self) -> Result<(), Self::Error> {
        self.app.update();
        self.advance_generation()?;
        self.update_count = self.update_count.saturating_add(1);
        Ok(())
    }

    fn reset(&mut self) {
        self.restart();
    }
}
