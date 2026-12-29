//! Runtime host for the POC's geometry-only cube compositions.
//!
//! This path deliberately uses the same USF App, ECS, and observation
//! contracts as the gravity content, while installing no gravity machinery.
use std::collections::{BTreeMap, BTreeSet};

#[path = "cube_generation.rs"]
mod generation;
use generation::{register_streaming_schedule, CubeStreamingState};

#[path = "cube_universe_state/commands.rs"]
mod commands;
#[path = "cube_universe_state/observation.rs"]
mod observation;
use observation::{
    field_entity, field_instance, logical_phenomenon_entity, parse_scale, realization_entity,
    semantic_entity,
};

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
        cubes::{
            region_is_contained_in_box, CubePhenomenonRelation, CubePhenomenonRelationKind,
            CubeSpatialChartMapping, CubeUniverseDefinition,
        },
        poc::{PocScale, PocScaleMembership},
    },
};

pub struct CubeUniverseState {
    seed: u64,
    definition: CubeUniverseDefinition,
    app: App,
    phenomenon_relations: Vec<CubePhenomenonRelation>,
    spatial_chart_mappings: Vec<CubeSpatialChartMapping>,
    update_count: u64,
    next_phenomenon_id: u64,
    next_realization_id: u64,
}

impl CubeUniverseState {
    fn streaming_state(&self) -> CubeStreamingState {
        self.app
            .world()
            .get_resource::<CubeStreamingState>()
            .cloned()
            .expect("cube app installs its streaming state resource")
    }

    fn set_streaming_state(&mut self, mut state: CubeStreamingState) {
        // Any accepted residency or edit mutation invalidates the no-op key
        // for the previously serviced view.
        state.last_view_service = None;
        self.app.world_mut().insert_resource(state);
    }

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
        let phenomenon_relations = definition.phenomenon_relations.clone();
        let spatial_chart_mappings = definition.spatial_chart_mappings.clone();
        let next_realization_id = definition
            .realizations
            .iter()
            .map(|item| item.id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let app = install(&definition, seed);
        Self {
            seed,
            definition,
            app,
            phenomenon_relations,
            spatial_chart_mappings,
            update_count: 0,
            next_phenomenon_id,
            next_realization_id,
        }
    }

    fn restart(&mut self) {
        self.app = install(&self.definition, self.seed);
        self.phenomenon_relations
            .clone_from(&self.definition.phenomenon_relations);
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
        for relation in self.phenomenon_relations.iter().filter(|relation| {
            relation.kind == CubePhenomenonRelationKind::PartOf
                && relation.target_realization == realization_id
        }) {
            let mapping = self
                .spatial_chart_mappings
                .iter()
                .find(|mapping| {
                    mapping.source == relation.source_realization
                        && mapping.target == relation.target_realization
                })
                .ok_or_else(|| {
                    RuntimeError("intrinsic part has no mapping into its parent".into())
                })?;
            if !region_is_contained_in_box(
                mapping.source_region_in_target,
                changed_procedure.center,
                changed_procedure.half_extent,
            ) {
                return Err(RuntimeError(
                    "geometry edit would move an intrinsic part outside its parent".into(),
                ));
            }
        }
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
        drop(world);
        let mut streaming = self.streaming_state();
        if streaming.generated_parent.contains_key(&realization_id) {
            streaming.pinned.insert(realization_id);
        }
        self.set_streaming_state(streaming);
        Ok(())
    }
}

fn install(definition: &CubeUniverseDefinition, seed: u64) -> App {
    let mut app = App::new();
    register_streaming_schedule(&mut app);
    app.world_mut().insert_resource(seed);
    app.world_mut()
        .insert_resource(CubeStreamingState::from_definition(definition));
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

pub(super) fn classify(procedure: &BoxProcedure) -> SolidGeometry {
    BoxClassifier.classify(procedure)
}

impl CubeUniverseState {
    fn remove_realization(&mut self, id: RealizationId) -> Result<(), RuntimeError> {
        let streaming = self.streaming_state();
        let generated_children = streaming
            .generated_parent
            .iter()
            .filter(|(_, parent)| **parent == id)
            .filter_map(|(child_id, _)| {
                realization_entity(&self.app.world(), *child_id).and_then(|entity| {
                    self.app
                        .world()
                        .entity(entity)
                        .get::<CubeRealization, TableStorage>()
                        .map(|child| (*child_id, child.phenomenon))
                })
            })
            .collect::<Vec<_>>();
        for (child_id, child_phenomenon) in generated_children {
            self.remove_realization(child_id)?;
            self.phenomenon_relations.retain(|relation| {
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
        self.phenomenon_relations.retain(|relation| {
            !(relation.source == realization.phenomenon
                && relation.source_scale == realization.scale)
                && !(relation.target == realization.phenomenon
                    && relation.target_scale == realization.scale)
        });
        let mut streaming = self.streaming_state();
        streaming.generated_parent.remove(&id);
        streaming.pinned.remove(&id);
        streaming.expandable.remove(&id);
        streaming.frontier.retain(|task| task.parent != id);
        self.set_streaming_state(streaming);
        Ok(())
    }

    fn invalidate_generated_descendants(
        &mut self,
        parent: RealizationId,
    ) -> Result<(), RuntimeError> {
        let streaming = self.streaming_state();
        let mut pending = vec![parent];
        let mut visited = BTreeSet::new();
        while let Some(owner) = pending.pop() {
            if !visited.insert(owner) {
                continue;
            }
            for (child, generated_parent) in &streaming.generated_parent {
                if *generated_parent != owner {
                    continue;
                }
                if streaming.pinned.contains(child) {
                    return Err(RuntimeError(
                        "cannot revise generated parent geometry while a descendant has an accepted runtime edit".into(),
                    ));
                }
                pending.push(*child);
            }
        }
        if streaming.expandable.contains(&parent) {
            // Reserve regeneration before deleting children. If the bounded
            // queue cannot accept the parent, preserve the current world.
            if !self.requeue_expandable_parent(parent)? {
                return Err(RuntimeError(
                    "cannot revise generated geometry while its parent is outside the bounded streaming frontier".into(),
                ));
            }
        }
        let children = streaming
            .generated_parent
            .iter()
            .filter(|(_, generated_parent)| **generated_parent == parent)
            .filter_map(|(child_id, _)| {
                realization_entity(&self.app.world(), *child_id).and_then(|entity| {
                    self.app
                        .world()
                        .entity(entity)
                        .get::<CubeRealization, TableStorage>()
                        .map(|child| (*child_id, child.phenomenon))
                })
            })
            .collect::<Vec<_>>();
        for (child_id, child_phenomenon) in children {
            self.remove_realization(child_id)?;
            self.phenomenon_relations.retain(|relation| {
                relation.source != child_phenomenon && relation.target != child_phenomenon
            });
            self.remove_logical_phenomenon_if_unrealized(child_phenomenon);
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
        // Explicit runtime creation changes the observed field and geometry.
        // It is not a recursive-generation root, but the current view must be
        // serviced again so stale residency decisions are not reused.
        if let Some(mut streaming) = self
            .app
            .world_mut()
            .get_resource_mut::<CubeStreamingState>()
        {
            streaming.last_view_service = None;
        }
        self.spatial_chart_mappings
            .retain(|mapping| mapping.source != realization_id && mapping.target != realization_id);
        Ok(())
    }
}
