//! Runtime host for the POC's geometry-only cube compositions.
//!
//! This path deliberately uses the same USF App, ECS, and observation
//! contracts as the gravity content, while installing no gravity machinery.
use usf_app::App;
use usf_core::{
    definition::DefinitionInventory,
    field::{Field, FieldId, FieldInstance},
    phenomenon::PhenomenonId,
    runtime::{
        FieldContributionSnapshot, FieldProcedureSnapshot, FieldSnapshot, InspectableValue,
        ObservationContext, PhenomenonPropertySnapshot, PhenomenonRelationSnapshot,
        PhenomenonSnapshot, RuntimeAccess, RuntimeCommand, RuntimeCommandOutcome, RuntimeError,
        ScaleObservationContext, ScaleSelection, SemanticStateSnapshot, SemanticSubjectSnapshot,
        SpatialExtent, SpatialGeometrySnapshot, UniverseSnapshot,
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
    phenomena::cube::{self, Cube, GeometryMesh, GeometryName},
    semantic_states::solid_geometry::{self, SolidGeometry},
    universes::{
        cubes::{CubePhenomenonRelation, CubeRelationKind, CubeUniverseDefinition},
        poc::{PocScale, PocScaleMembership},
    },
};

pub struct CubeUniverseState {
    seed: u64,
    definition: CubeUniverseDefinition,
    app: App,
    relations: Vec<CubePhenomenonRelation>,
    update_count: u64,
    next_phenomenon_id: u64,
}

impl CubeUniverseState {
    pub fn new(seed: u64, definition: CubeUniverseDefinition) -> Self {
        definition
            .validate()
            .expect("authored cube composition is valid");
        let next_phenomenon_id = definition
            .manifestations
            .iter()
            .map(|item| item.procedure.phenomenon_id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let relations = definition.relations.clone();
        let app = install(&definition, seed);
        Self {
            seed,
            definition,
            app,
            relations,
            update_count: 0,
            next_phenomenon_id,
        }
    }

    fn restart(&mut self) {
        self.app = install(&self.definition, self.seed);
        self.relations.clone_from(&self.definition.relations);
        self.update_count = 0;
        self.next_phenomenon_id = self
            .definition
            .manifestations
            .iter()
            .map(|item| item.procedure.phenomenon_id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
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
        let field = field_instance(self.app.world(), scale).ok_or_else(|| {
            RuntimeError(format!(
                "Box Field is unavailable at scale {}",
                scale.label()
            ))
        })?;
        let mut procedures = field.procedures().cloned().collect::<Vec<_>>();
        let procedure = procedures
            .iter_mut()
            .find(|procedure| procedure.phenomenon_id == id)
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
        let field_entity = field_entity(&self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field representation changed during edit".into()))?;
        let phenomenon_entity = phenomenon_entity(self.app.world(), id, scale)
            .ok_or_else(|| RuntimeError(format!("geometry Phenomenon {} disappeared", id.get())))?;
        let semantic_entity = semantic_entity(self.app.world(), id, scale).ok_or_else(|| {
            RuntimeError(format!("geometry Semantic State {} disappeared", id.get()))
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
            .entity_mut(phenomenon_entity)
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
    for scale in &definition.scales {
        let procedures = definition
            .manifestations
            .iter()
            .filter(|item| item.scale == scale.scale)
            .map(|item| item.procedure.clone())
            .collect::<Vec<_>>();
        for item in definition
            .manifestations
            .iter()
            .filter(|item| item.scale == scale.scale)
        {
            let accepted = classify(&item.procedure);
            let state = solid_geometry::instance(
                item.procedure.phenomenon_id,
                scale.scale.label(),
                accepted.clone(),
            );
            let (phenomenon, name, mesh) =
                cube::manifestation(item.procedure.phenomenon_id, item.name.clone(), &accepted);
            app.world_mut().spawn((
                PocScaleMembership(scale.scale),
                phenomenon,
                name,
                mesh,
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

fn phenomenon_entity(
    world: WorldRef<'_>,
    id: PhenomenonId,
    scale: PocScale,
) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        let reference = world.entity(*entity);
        belongs_to_scale(&reference, scale)
            && reference
                .get::<Phenomenon<Cube>, TableStorage>()
                .is_some_and(|item| item.id() == id)
    })
}

fn semantic_entity(
    world: WorldRef<'_>,
    id: PhenomenonId,
    scale: PocScale,
) -> Option<usf_ecs::Entity> {
    world.entities().find(|entity| {
        let reference = world.entity(*entity);
        belongs_to_scale(&reference, scale)
            && reference
                .get::<AcceptedSemanticState<SolidGeometry, PhenomenonId>, TableStorage>()
                .is_some_and(|item| *item.state().subject() == id)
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
            if !belongs_to_scale(&reference, scale) {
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
    relations: &[CubePhenomenonRelation],
) -> Vec<PhenomenonSnapshot> {
    let mut result = world
        .entities()
        .filter_map(|entity| {
            let reference = world.entity(entity);
            if !belongs_to_scale(&reference, scale) {
                return None;
            }
            let phenomenon = reference.get::<Phenomenon<Cube>, TableStorage>()?;
            let name = reference.get::<GeometryName, TableStorage>()?;
            let accepted = reference
                .get::<AcceptedSemanticState<SolidGeometry, PhenomenonId>, TableStorage>()?;
            let state = accepted.state().state();
            Some(PhenomenonSnapshot {
                id: phenomenon.id(),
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
                parent_id: relations
                    .iter()
                    .find(|relation| {
                        relation.kind == CubeRelationKind::PartOf
                            && relation.source == phenomenon.id()
                            && relation.source_scale == scale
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
    result.sort_by_key(|item| item.id);
    result
}

fn geometry_for_scale(world: WorldRef<'_>, scale: PocScale) -> Vec<SpatialGeometrySnapshot> {
    let mut result = world
        .entities()
        .filter_map(|entity| {
            let reference = world.entity(entity);
            if !belongs_to_scale(&reference, scale) {
                return None;
            }
            let phenomenon = reference.get::<Phenomenon<Cube>, TableStorage>()?;
            let name = reference.get::<GeometryName, TableStorage>()?;
            let mesh = reference.get::<GeometryMesh, TableStorage>()?;
            Some(SpatialGeometrySnapshot {
                phenomenon_id: phenomenon.id(),
                scale: scale.label().to_string(),
                name: name.0.clone(),
                vertices: mesh.vertices.clone(),
                triangles: mesh.triangles.clone(),
            })
        })
        .collect::<Vec<_>>();
    result.sort_by_key(|mesh| mesh.phenomenon_id);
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

fn relation_snapshots(relations: &[CubePhenomenonRelation]) -> Vec<PhenomenonRelationSnapshot> {
    relations
        .iter()
        .map(|relation| PhenomenonRelationSnapshot {
            kind: match relation.kind {
                CubeRelationKind::Refines => "refines",
                CubeRelationKind::PartOf => "part-of",
            }
            .into(),
            source: relation.source,
            target: relation.target,
            source_scale: relation.source_scale.label().to_string(),
            target_scale: relation.target_scale.label().to_string(),
            source_region_center: relation
                .source_region_in_target
                .map(|region| region.center_in_target),
            source_region_half_extent: relation
                .source_region_in_target
                .map(|region| region.half_extent_in_target),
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
            .flat_map(|&scale| phenomena_for_scale(self.app.world(), scale, &self.relations))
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
            phenomenon_relations: relation_snapshots(&self.relations),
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
            RuntimeCommand::SetPhenomenonProperty { phenomenon_id, scale, property_id, value } => {
                let scale = parse_scale(&self.definition, &scale)?;
                self.set_geometry_property(phenomenon_id, scale, &property_id, value)?;
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::RemovePhenomenon { phenomenon_id } => {
                let scales = self.definition.scales.iter().map(|entry| entry.scale).collect::<Vec<_>>();
                for scale in scales {
                    self.remove_manifestation(phenomenon_id, scale)?;
                }
                self.relations.retain(|relation| relation.source != phenomenon_id && relation.target != phenomenon_id);
                Ok(RuntimeCommandOutcome::Applied)
            }
            RuntimeCommand::RemoveFieldContribution { field_id, scale, procedure_id } => {
                if field_id != BoxField::DEFINITION_ID { return Err(RuntimeError(format!("unknown Field `{field_id}`"))); }
                let scale = parse_scale(&self.definition, &scale)?;
                let field = field_instance(self.app.world(), scale).ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
                let id = field.procedures().find(|procedure| procedure.id == procedure_id)
                    .map(|procedure| procedure.phenomenon_id)
                    .ok_or_else(|| RuntimeError(format!("unknown Box procedure `{procedure_id}`")))?;
                self.remove_manifestation(id, scale)?;
                self.relations.retain(|relation| !(relation.source == id && relation.source_scale == scale)
                    && !(relation.target == id && relation.target_scale == scale));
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
                self.add_manifestation(id, scale, name, center, half_extent)?;
                Ok(RuntimeCommandOutcome::PhenomenonCreated(id))
            }
            RuntimeCommand::SetSemanticStateValue { .. } => Err(RuntimeError("edit the scale-local geometry properties; accepted Semantic State is derived from the Box Field procedure".into())),
            RuntimeCommand::SetFieldValue { .. } | RuntimeCommand::DuplicateSequenceItem { .. }
            | RuntimeCommand::ReplacePhenomenonRepresentation { .. } => Err(RuntimeError("operation is not defined by the cube content".into())),
        }
    }
}

impl CubeUniverseState {
    fn remove_manifestation(
        &mut self,
        id: PhenomenonId,
        scale: PocScale,
    ) -> Result<(), RuntimeError> {
        let field_entity = field_entity(&self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let field = field_instance(self.app.world(), scale).expect("field entity resolved");
        let procedures = field
            .procedures()
            .filter(|procedure| procedure.phenomenon_id != id)
            .cloned()
            .collect::<Vec<_>>();
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
        let phenomenon_entity = phenomenon_entity(self.app.world(), id, scale);
        let semantic_entity = semantic_entity(self.app.world(), id, scale);
        let mut world = self.app.world_mut();
        *world
            .entity_mut(field_entity)
            .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
            .expect("preflight found Box Field") = FieldRepresentation::new(FieldInstance::new(
            FieldId::new(BoxField::DEFINITION_ID),
            next_field,
        ));
        if let Some(entity) = phenomenon_entity {
            world.despawn(entity);
        }
        if let Some(entity) = semantic_entity {
            world.despawn(entity);
        }
        Ok(())
    }

    fn add_manifestation(
        &mut self,
        id: PhenomenonId,
        scale: PocScale,
        name: String,
        center: [f64; 3],
        half_extent: [f64; 3],
    ) -> Result<(), RuntimeError> {
        let field_entity = field_entity(&self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let field = field_instance(self.app.world(), scale).expect("field entity resolved");
        let mut procedures = field.procedures().cloned().collect::<Vec<_>>();
        if procedures
            .iter()
            .any(|procedure| procedure.phenomenon_id == id)
        {
            return Err(RuntimeError(format!(
                "Phenomenon {} already has a manifestation at scale {}",
                id.get(),
                scale.label()
            )));
        }
        let procedure = BoxProcedure {
            id: format!("cube-{}-{}", id.get(), scale.label()),
            phenomenon_id: id,
            center,
            half_extent,
        };
        let next_state = classify(&procedure);
        procedures.push(procedure);
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
        let state = solid_geometry::instance(id, scale.label(), next_state.clone());
        let (phenomenon, name, mesh) = cube::manifestation(id, name, &next_state);
        let mut world = self.app.world_mut();
        *world
            .entity_mut(field_entity)
            .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
            .expect("preflight found Box Field") = FieldRepresentation::new(FieldInstance::new(
            FieldId::new(BoxField::DEFINITION_ID),
            next_field,
        ));
        world.spawn((
            PocScaleMembership(scale),
            phenomenon,
            name,
            mesh,
            AcceptedSemanticState::new(state),
        ));
        Ok(())
    }
}

fn parse_scale(definition: &CubeUniverseDefinition, label: &str) -> Result<PocScale, RuntimeError> {
    let scale = label
        .parse::<i32>()
        .map(PocScale::new)
        .map_err(|_| RuntimeError(format!("invalid scale `{label}`")))?;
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
        self.update_count = self.update_count.saturating_add(1);
        Ok(())
    }

    fn reset(&mut self) {
        self.restart();
    }
}
