use super::*;

impl PocUniverseState {
    pub(super) fn set_geometry_property(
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

    pub(super) fn set_geometry_property_for_realization(
        &mut self,
        realization_id: RealizationId,
        id: PhenomenonId,
        scale: PocScale,
        property_id: &str,
        value: InspectableValue,
    ) -> Result<(), RuntimeError> {
        let field_entity = field_entity(&self.app.world(), scale).ok_or_else(|| {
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
        let semantic_entity =
            semantic_entity(&self.app.world(), realization_id).ok_or_else(|| {
                RuntimeError(format!(
                    "geometry Semantic State for realization {} disappeared",
                    realization_id.get()
                ))
            })?;
        let descendants = self.generated_descendants(realization_id)?;
        let descendant_ids = descendants.iter().copied().collect::<BTreeSet<_>>();
        let descendant_procedure_ids = self
            .app
            .world()
            .entities()
            .filter_map(|entity| {
                self.app
                    .world()
                    .entity(entity)
                    .get::<CubeRealization, TableStorage>()
                    .filter(|child| descendant_ids.contains(&child.id))
                    .map(|child| child.procedure_id.clone())
            })
            .collect::<BTreeSet<_>>();
        let mut procedures = {
            let world = self.app.world();
            world
                .entity(field_entity)
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .ok_or_else(|| RuntimeError("Box Field representation changed during edit".into()))?
                .representation()
                .procedures()
                .iter()
                .filter(|procedure| !descendant_procedure_ids.contains(&procedure.id))
                .cloned()
                .collect::<Vec<_>>()
        };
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
        let world = self.app.world();
        let topology = world
            .get_resource::<CubeRuntimeTopology>()
            .expect("cube app installs runtime topology");
        for relation in topology.phenomenon_relations().iter().filter(|relation| {
            relation.kind == CubePhenomenonRelationKind::PartOf
                && relation.target_realization == realization_id
        }) {
            let mapping = topology
                .spatial_chart_mappings()
                .iter()
                .find(|mapping| {
                    topology.chart_for_realization(relation.source_realization)
                        == Some(mapping.source)
                        && topology.chart_for_realization(relation.target_realization)
                            == Some(mapping.target)
                })
                .ok_or_else(|| {
                    RuntimeError("intrinsic part has no mapping into its parent".into())
                })?;
            if !mapping
                .source_region_in_target
                .is_contained_in_box(changed_procedure.center, changed_procedure.half_extent)
            {
                return Err(RuntimeError(
                    "geometry edit would move an intrinsic part outside its parent".into(),
                ));
            }
        }
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("box edit rejected: {error:?}")))?;
        let next_semantic =
            classify_box_procedure(self.geometry_content().classifier, &changed_procedure);
        let (vertices, triangles) =
            BoxProcedure::mesh_for(changed_procedure.center, changed_procedure.half_extent);
        {
            let world = self.app.world();
            let field_ready = world
                .entity(field_entity)
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_some();
            let mesh_ready = world
                .entity(realization_entity)
                .get::<GeometryMesh, TableStorage>()
                .is_some();
            let semantic_ready = world
                .entity(semantic_entity)
                .get::<AcceptedSemanticState<SolidGeometry, String>, TableStorage>()
                .is_some();
            if !(field_ready && mesh_ready && semantic_ready) {
                return Err(RuntimeError(
                    "geometry edit targets incomplete accepted ECS state".into(),
                ));
            }
        }
        let roots = descendants.into_iter().collect::<Vec<_>>();
        self.remove_realizations(&roots, false)?;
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
            .get_mut::<AcceptedSemanticState<SolidGeometry, String>, TableStorage>()
            .expect("preflight found accepted geometry Semantic State") =
            AcceptedSemanticState::new(next_semantic);
        drop(world);
        if let Some(mut streaming) = self
            .app
            .world_mut()
            .get_resource_mut::<CubeGenerationState>()
        {
            if streaming.generated_parent.contains_key(&realization_id) {
                std::sync::Arc::make_mut(&mut streaming.edited_realizations).insert(realization_id);
            }
        }
        self.invalidate_view_service();
        Ok(())
    }
}
