use super::topology::RuntimeCubeChart;
use super::*;

impl PocUniverseState {
    pub(super) fn add_realization(
        &mut self,
        id: PhenomenonId,
        scale: PocScale,
        name: String,
        center: [f64; 3],
        half_extent: [f64; 3],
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
        let spawn_logical = logical_phenomenon_entity(&self.app.world(), id).is_none();
        let mut procedures = self
            .app
            .world()
            .entity(field_entity)
            .get::<FieldRepresentation<BoxField>, TableStorage>()
            .map(|field| field.representation().procedures().to_vec())
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let procedure = BoxProcedure {
            id: format!("cube-realization-{}", realization_id.get()),
            chart_id,
            center,
            half_extent,
        };
        let (realization, accepted, realization_name, mesh) = prepare_cube_realization(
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
                name: name.clone(),
                local_center: center,
                local_half_extent: half_extent,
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
            if spawn_logical {
                world.spawn((Phenomenon::<Cube>::new(id), CubeName(name.clone())));
            }
            *world
                .get_resource_mut::<CubeRuntimeTopology>()
                .expect("preflight found cube runtime topology") = next_topology;
            world.spawn((realization, realization_name, mesh));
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
