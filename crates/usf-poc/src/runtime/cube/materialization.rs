use super::topology::RuntimeCubeChart;
use super::*;

impl PocUniverseState {
    pub(super) fn add_realization(
        &mut self,
        id: PhenomenonId,
        scale: PocScale,
        name: String,
        center: crate::Point3,
        half_extent: crate::Vec3,
    ) -> Result<(), RuntimeError> {
        let mut next_topology = self
            .app
            .world()
            .get_resource::<CubeRuntimeTopology>()
            .cloned()
            .ok_or_else(|| RuntimeError("cube runtime topology is unavailable".into()))?;
        let realization_id = next_topology.allocate_realization_id()?;
        let chart_id = next_topology.allocate_realization_chart_id()?;
        let field_entity = field_entity(&self.app.world(), scale)
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        if logical_phenomenon_entity(&self.app.world(), id).is_some() {
            return Err(RuntimeError(format!(
                "Phenomenon {} already has a scale-local entity",
                id.get()
            )));
        }
        let mut procedures = self
            .app
            .world()
            .entity(field_entity)
            .get::<FieldRepresentation<BoxField>, TableStorage>()
            .map(|field| field.representation().procedures().to_vec())
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let bounds = crate::math::geometry::Aabb3::from_center_half_extent(center, half_extent)
            .ok_or_else(|| RuntimeError("cube realization has invalid bounds".into()))?;
        let procedure = BoxProcedure {
            id: format!("cube-realization-{}", realization_id.get()),
            chart_id,
            bounds,
        };
        let (realization, accepted, phenomenon, name, mesh) = prepare_cube_realization(
            realization_id,
            scale,
            name.clone(),
            id,
            self.cube_content().classifier,
            &procedure,
        );
        procedures.push(procedure);
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
        {
            let world = self.app.world();
            if world
                .entity(field_entity)
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_none()
            {
                return Err(RuntimeError(
                    "Box Field representation changed during creation".into(),
                ));
            }
        }
        next_topology.register_realization_chart(
            realization_id,
            RuntimeCubeChart {
                id: chart_id,
                scale,
                name: name.0.clone(),
                local_bounds: bounds,
            },
        );
        {
            let mut world = self.app.world_mut();
            *world
                .entity_mut(field_entity)
                .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
                .expect("preflight found Box Field") = FieldRepresentation::new(
                FieldInstance::new(FieldId::new(BoxField::DEFINITION_ID), next_field),
            );
            *world
                .get_resource_mut::<CubeRuntimeTopology>()
                .expect("preflight found cube runtime topology") = next_topology;
            world.spawn((phenomenon, realization, name, mesh));
            world.spawn((
                RealizationSubject(realization_id),
                AcceptedSemanticState::new(accepted),
            ));
        }
        // Explicit runtime creation changes the observed field and geometry.
        // It is not a recursive-generation root, but the current view must be
        // serviced again so stale residency decisions are not reused.
        surface_chunks::clear(self);
        Ok(())
    }
}
