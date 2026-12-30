use super::*;

impl PocUniverseState {
    pub(super) fn set_geometry_property(
        &mut self,
        id: PhenomenonId,
        scale: PocScale,
        property_id: &str,
        value: InspectableValue,
    ) -> Result<(), RuntimeError> {
        let world = self.app.world();
        let matches = world
            .entities()
            .filter_map(|entity| {
                let entity = world.entity(entity);
                let realization = entity.get::<CubeRealization, TableStorage>()?;
                let phenomenon = entity.get::<Phenomenon<Cube>, TableStorage>()?;
                (realization.scale == scale && phenomenon.id() == id).then_some(realization.id)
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
        let phenomenon_id = self
            .app
            .world()
            .entity(realization_entity)
            .get::<Phenomenon<Cube>, TableStorage>()
            .map(Phenomenon::id)
            .ok_or_else(|| RuntimeError("Cube realization has no Phenomenon identity".into()))?;
        if phenomenon_id != id || realization.scale != scale {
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
        let mut procedures = {
            let world = self.app.world();
            world
                .entity(field_entity)
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .ok_or_else(|| RuntimeError("Box Field representation changed during edit".into()))?
                .representation()
                .procedures()
                .to_vec()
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
        let mut center = procedure
            .bounds
            .center()
            .ok_or_else(|| RuntimeError("box edit rejected: invalid bounds".into()))?;
        let mut half_extent = procedure
            .bounds
            .half_extent()
            .ok_or_else(|| RuntimeError("box edit rejected: invalid bounds".into()))?;
        match property_id {
            "center" => center = crate::Point3(vector),
            "half_extent" if vector.iter().all(|value| *value > 0.0) => {
                half_extent = crate::Vec3(vector)
            }
            "half_extent" => return Err(RuntimeError("box half extents must be positive".into())),
            _ => {
                return Err(RuntimeError(format!(
                    "unsupported geometry property `{property_id}`"
                )));
            }
        }
        procedure.bounds =
            crate::math::geometry::Aabb3::from_center_half_extent(center, half_extent)
                .ok_or_else(|| RuntimeError("box edit rejected: invalid geometry".into()))?;
        let changed_procedure = procedure.clone();
        if !changed_procedure.is_valid() {
            return Err(RuntimeError("box edit rejected: invalid geometry".into()));
        }
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("box edit rejected: {error:?}")))?;
        let next_semantic =
            classify_box_procedure(self.cube_content().classifier, &changed_procedure);
        let mesh = crate::usf_content::math::geometry::cube::CubeGeometry::from_bounds(
            changed_procedure.bounds,
        )
        .mesh()
        .expect("validated Box procedure has finite positive extents");
        let mesh = crate::usf_content::capabilities::mesh::Mesh(mesh);
        let mut next_topology = self
            .app
            .world()
            .get_resource::<CubeRuntimeTopology>()
            .cloned()
            .ok_or_else(|| RuntimeError("cube runtime topology is unavailable".into()))?;
        if !next_topology.update_realization_bounds(
            realization_id,
            realization.chart_id,
            changed_procedure.bounds,
        ) {
            return Err(RuntimeError(
                "geometry realization chart is unavailable during edit".into(),
            ));
        }
        {
            let world = self.app.world();
            let field_ready = world
                .entity(field_entity)
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_some();
            let mesh_ready = world
                .entity(realization_entity)
                .get::<crate::usf_content::capabilities::mesh::Mesh, TableStorage>()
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
        {
            let mut world = self.app.world_mut();
            *world
                .entity_mut(field_entity)
                .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
                .expect("preflight found Box Field") = FieldRepresentation::new(
                FieldInstance::new(FieldId::new(BoxField::DEFINITION_ID), next_field),
            );
            *world
                .entity_mut(realization_entity)
                .get_mut::<crate::usf_content::capabilities::mesh::Mesh, TableStorage>()
                .expect("preflight found geometry mesh") = mesh;
            *world
                .entity_mut(semantic_entity)
                .get_mut::<AcceptedSemanticState<SolidGeometry, String>, TableStorage>()
                .expect("preflight found accepted geometry Semantic State") =
                AcceptedSemanticState::new(next_semantic);
            *world
                .get_resource_mut::<CubeRuntimeTopology>()
                .expect("preflight found cube runtime topology") = next_topology;
        }
        surface_chunks::clear(self);
        Ok(())
    }
}
