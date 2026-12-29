//! Runtime host for the POC's geometry-only cube compositions.
//!
//! This path deliberately uses the same USF App, ECS, and observation
//! contracts as the gravity content, while installing no gravity machinery.
use std::collections::{BTreeMap, BTreeSet};

#[path = "cube_generation.rs"]
mod generation;
use generation::{CubeStreamingState, register_streaming_schedule};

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
    Classifier, UniverseState,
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
};
use usf_ecs::{
    TableStorage, WorldRef,
    semantic::{AcceptedSemanticState, FieldRepresentation, Phenomenon},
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
            CubePhenomenonRelation, CubePhenomenonRelationKind, CubeSpatialChartMapping,
            CubeUniverseDefinition, region_is_contained_in_box,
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

struct RealizationAddition {
    phenomenon: PhenomenonId,
    realization: RealizationId,
    scale: PocScale,
    name: String,
    center: [f64; 3],
    half_extent: [f64; 3],
    spawn_logical: bool,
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
                )));
            }
            _ => {
                return Err(RuntimeError(format!(
                    "Phenomenon {} has multiple realizations at scale {}; target one by realization ID",
                    id.get(),
                    scale.label()
                )));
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
                ));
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
                )));
            }
        }
        let changed_procedure = procedure.clone();
        if !changed_procedure.is_valid() {
            return Err(RuntimeError("box edit rejected: invalid geometry".into()));
        }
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
        BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("box edit rejected: {error:?}")))?;
        let next_semantic = classify(&changed_procedure);
        let (vertices, triangles) = changed_procedure.mesh();
        self.invalidate_generated_descendants(realization_id)?;
        let field_entity = field_entity(&self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field representation changed during edit".into()))?;
        let mut current_procedures = field_instance(self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field representation changed during edit".into()))?
            .procedures()
            .cloned()
            .collect::<Vec<_>>();
        let current_procedure = current_procedures
            .iter_mut()
            .find(|procedure| procedure.id == changed_procedure.id)
            .ok_or_else(|| RuntimeError("edited Box procedure disappeared".into()))?;
        *current_procedure = changed_procedure;
        let next_field = BoxField::new(current_procedures)
            .map_err(|error| RuntimeError(format!("box edit rejected: {error:?}")))?;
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
    /// Apply an explicit runtime removal. Generated content needs a tombstone,
    /// otherwise its still-active parent recipe would recreate it immediately.
    fn remove_realization(&mut self, id: RealizationId) -> Result<(), RuntimeError> {
        self.remove_realizations(&[id], true)
    }

    fn remove_realizations(
        &mut self,
        roots: &[RealizationId],
        suppress_roots: bool,
    ) -> Result<(), RuntimeError> {
        if roots.is_empty() {
            return Ok(());
        }
        let streaming = self.streaming_state();
        let mut children_by_parent = BTreeMap::<RealizationId, Vec<RealizationId>>::new();
        for (&child, &parent) in &streaming.generated_parent {
            children_by_parent.entry(parent).or_default().push(child);
        }
        let mut removed = BTreeSet::new();
        let mut pending = roots.to_vec();
        while let Some(id) = pending.pop() {
            if !removed.insert(id) {
                continue;
            }
            if let Some(children) = children_by_parent.get(&id) {
                pending.extend(children.iter().copied());
            }
        }

        let mut entities = BTreeMap::new();
        let mut realizations = BTreeMap::new();
        let mut semantic_entities = BTreeMap::new();
        let mut logical_entities = BTreeMap::new();
        let mut remaining_phenomena = BTreeSet::new();
        let mut fields = BTreeMap::<PocScale, (usf_ecs::Entity, BoxField)>::new();
        let world = self.app.world();
        for entity in world.entities() {
            let reference = world.entity(entity);
            if let Some(realization) = reference.get::<CubeRealization, TableStorage>() {
                if removed.contains(&realization.id) {
                    entities.insert(realization.id, entity);
                    realizations.insert(realization.id, realization.clone());
                } else {
                    remaining_phenomena.insert(realization.phenomenon);
                }
            }
            if let Some(subject) = reference.get::<RealizationSubject, TableStorage>() {
                if removed.contains(&subject.0) {
                    semantic_entities.insert(subject.0, entity);
                }
            }
            if let Some(phenomenon) = reference.get::<Phenomenon<Cube>, TableStorage>() {
                logical_entities.insert(phenomenon.id(), entity);
            }
            if let Some(field) = reference.get::<FieldRepresentation<BoxField>, TableStorage>() {
                let scale = reference
                    .get::<PocScaleMembership, TableStorage>()
                    .map(|membership| membership.0)
                    .or_else(|| {
                        reference
                            .get::<CubeRealization, TableStorage>()
                            .map(|realization| realization.scale)
                    });
                if let Some(scale) = scale {
                    fields
                        .entry(scale)
                        .or_insert_with(|| (entity, field.representation().clone()));
                }
            }
        }
        for id in roots {
            if !realizations.contains_key(id) {
                return Err(RuntimeError(format!("unknown realization {}", id.get())));
            }
        }

        let mut procedures_by_scale = BTreeMap::<PocScale, BTreeSet<String>>::new();
        let mut removed_phenomena = BTreeSet::new();
        for realization in realizations.values() {
            procedures_by_scale
                .entry(realization.scale)
                .or_default()
                .insert(realization.procedure_id.clone());
            removed_phenomena.insert(realization.phenomenon);
        }
        let mut field_updates = Vec::with_capacity(procedures_by_scale.len());
        for (scale, procedure_ids) in procedures_by_scale {
            let (entity, field) = fields.get(&scale).ok_or_else(|| {
                RuntimeError(format!(
                    "Box Field is unavailable at scale {}",
                    scale.label()
                ))
            })?;
            let procedures = field
                .procedures()
                .filter(|procedure| !procedure_ids.contains(&procedure.id))
                .cloned()
                .collect();
            let next_field = BoxField::new(procedures)
                .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
            field_updates.push((*entity, next_field));
        }
        let removed_logical = removed_phenomena
            .into_iter()
            .filter(|phenomenon| !remaining_phenomena.contains(phenomenon))
            .collect::<BTreeSet<_>>();
        let mut entity_removals = entities.values().copied().collect::<Vec<_>>();
        entity_removals.extend(semantic_entities.values().copied());
        entity_removals.extend(
            removed_logical
                .iter()
                .filter_map(|id| logical_entities.get(id).copied()),
        );
        entity_removals.sort_unstable_by_key(|entity| entity.to_bits());
        entity_removals.dedup();

        let mut next_streaming = streaming;
        if suppress_roots {
            next_streaming.suppressed.extend(
                roots
                    .iter()
                    .filter(|id| next_streaming.generated_parent.contains_key(id))
                    .copied(),
            );
        }
        next_streaming
            .generated_parent
            .retain(|child, parent| !removed.contains(child) && !removed.contains(parent));
        next_streaming
            .expandable
            .retain(|id, _| !removed.contains(id));
        next_streaming.pinned.retain(|id| !removed.contains(id));

        // All fallible field reconstruction and identity resolution is complete
        // before any accepted ECS or relationship state is changed.
        let mut world = self.app.world_mut();
        for (entity, field) in field_updates {
            *world
                .entity_mut(entity)
                .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
                .expect("preflight found Box Field") = FieldRepresentation::new(
                FieldInstance::new(FieldId::new(BoxField::DEFINITION_ID), field),
            );
        }
        for entity in entity_removals {
            world.despawn(entity);
        }
        drop(world);

        self.spatial_chart_mappings.retain(|mapping| {
            !removed.contains(&mapping.source) && !removed.contains(&mapping.target)
        });
        self.phenomenon_relations.retain(|relation| {
            !removed.contains(&relation.source_realization)
                && !removed.contains(&relation.target_realization)
                && !removed_logical.contains(&relation.source)
                && !removed_logical.contains(&relation.target)
        });
        next_streaming.last_view_service = None;
        self.app.world_mut().insert_resource(next_streaming);
        Ok(())
    }

    fn invalidate_generated_descendants(
        &mut self,
        parent: RealizationId,
    ) -> Result<(), RuntimeError> {
        let streaming = self.streaming_state();
        let mut children_by_parent = BTreeMap::<RealizationId, Vec<RealizationId>>::new();
        for (&child, &owner) in &streaming.generated_parent {
            children_by_parent.entry(owner).or_default().push(child);
        }
        let mut pending = vec![parent];
        let mut visited = BTreeSet::new();
        while let Some(owner) = pending.pop() {
            if !visited.insert(owner) {
                continue;
            }
            if let Some(children) = children_by_parent.get(&owner) {
                for child in children {
                    if streaming.pinned.contains(child) {
                        return Err(RuntimeError(
                            "cannot revise generated parent geometry while a descendant has an accepted runtime edit".into(),
                        ));
                    }
                    pending.push(*child);
                }
            }
        }
        let children = children_by_parent.get(&parent).cloned().unwrap_or_default();
        self.remove_realizations(&children, false)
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
        if realization_ids.is_empty() {
            return Ok(());
        }
        self.remove_realizations(&realization_ids, true)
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
        let spawn_logical = logical_phenomenon_entity(&self.app.world(), id).is_none();
        self.add_realization_with_field_entity(
            id,
            realization_id,
            scale,
            name,
            center,
            half_extent,
            field_entity,
            spawn_logical,
        )
    }

    fn add_realization_with_field_entity(
        &mut self,
        id: PhenomenonId,
        realization_id: RealizationId,
        scale: PocScale,
        name: String,
        center: [f64; 3],
        half_extent: [f64; 3],
        field_entity: usf_ecs::Entity,
        spawn_logical: bool,
    ) -> Result<(), RuntimeError> {
        self.add_realizations_with_field_entity(
            field_entity,
            vec![RealizationAddition {
                phenomenon: id,
                realization: realization_id,
                scale,
                name,
                center,
                half_extent,
                spawn_logical,
            }],
        )
    }

    fn add_realizations_with_field_entity(
        &mut self,
        field_entity: usf_ecs::Entity,
        additions: Vec<RealizationAddition>,
    ) -> Result<(), RuntimeError> {
        if additions.is_empty() {
            return Ok(());
        }
        let field = self
            .app
            .world()
            .entity(field_entity)
            .get::<FieldRepresentation<BoxField>, TableStorage>()
            .map(|field| field.representation().clone())
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let mut procedures = field.procedures().cloned().collect::<Vec<_>>();
        let added_realizations = additions
            .iter()
            .map(|addition| addition.realization)
            .collect::<BTreeSet<_>>();
        let mut staged = Vec::with_capacity(additions.len());
        for addition in additions {
            let procedure = BoxProcedure {
                id: format!("cube-realization-{}", addition.realization.get()),
                phenomenon_id: addition.phenomenon,
                center: addition.center,
                half_extent: addition.half_extent,
            };
            let procedure_id = procedure.id.clone();
            let next_state = classify(&procedure);
            procedures.push(procedure);
            staged.push((addition, procedure_id, next_state));
        }
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
        let staged = staged
            .into_iter()
            .map(|(addition, procedure_id, state)| {
                let accepted = solid_geometry::instance(
                    addition.phenomenon,
                    addition.realization,
                    addition.scale.label(),
                    state.clone(),
                );
                let (name, mesh) =
                    cube::manifestation(addition.phenomenon, addition.name.clone(), &state);
                let realization = CubeRealization {
                    id: addition.realization,
                    phenomenon: addition.phenomenon,
                    scale: addition.scale,
                    procedure_id,
                };
                (addition, accepted, name, mesh, realization)
            })
            .collect::<Vec<_>>();
        let mut world = self.app.world_mut();
        *world
            .entity_mut(field_entity)
            .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
            .expect("preflight found Box Field") = FieldRepresentation::new(FieldInstance::new(
            FieldId::new(BoxField::DEFINITION_ID),
            next_field,
        ));
        for (addition, accepted, name, mesh, realization) in staged {
            if addition.spawn_logical {
                world.spawn((
                    Phenomenon::<Cube>::new(addition.phenomenon),
                    CubeName(addition.name),
                ));
            }
            world.spawn((realization, name, mesh));
            world.spawn((
                RealizationSubject(addition.realization),
                AcceptedSemanticState::new(accepted),
            ));
        }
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
        self.spatial_chart_mappings.retain(|mapping| {
            !added_realizations.contains(&mapping.source)
                && !added_realizations.contains(&mapping.target)
        });
        Ok(())
    }
}
