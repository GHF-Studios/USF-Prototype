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
        let (realization_id, chart_id) = {
            let mut world = self.app.world_mut();
            let mut topology = world
                .get_resource_mut::<CubeRuntimeTopology>()
                .expect("cube app installs runtime topology");
            (
                topology.allocate_realization_id()?,
                topology.allocate_chart_id()?,
            )
        };
        self.add_realization_with_id(
            id,
            realization_id,
            chart_id,
            scale,
            name,
            center,
            half_extent,
        )
    }

    pub(super) fn add_realization_with_id(
        &mut self,
        id: PhenomenonId,
        realization_id: RealizationId,
        chart_id: SpatialChartId,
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
            chart_id,
            scale,
            name,
            center,
            half_extent,
            field_entity,
            spawn_logical,
        )
    }

    pub(super) fn add_realization_with_field_entity(
        &mut self,
        id: PhenomenonId,
        realization_id: RealizationId,
        chart_id: SpatialChartId,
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
                chart_id,
                scale,
                name,
                center,
                half_extent,
                spawn_logical,
            }],
        )
    }

    pub(super) fn add_realizations_with_field_entity(
        &mut self,
        field_entity: usf_ecs::Entity,
        additions: Vec<RealizationAddition>,
    ) -> Result<(), RuntimeError> {
        if additions.is_empty() {
            return Ok(());
        }
        let mut procedures = self
            .app
            .world()
            .entity(field_entity)
            .get::<FieldRepresentation<BoxField>, TableStorage>()
            .map(|field| {
                field
                    .representation()
                    .procedures()
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .ok_or_else(|| RuntimeError("Box Field is unavailable".into()))?;
        let mut staged = Vec::with_capacity(additions.len());
        for addition in additions {
            let procedure = BoxProcedure {
                id: format!("cube-realization-{}", addition.realization.get()),
                chart_id: addition.chart_id,
                center: addition.center,
                half_extent: addition.half_extent,
            };
            let (realization, accepted, name, mesh) = prepare_cube_realization(
                addition.realization,
                addition.scale,
                addition.name.clone(),
                addition.phenomenon,
                self.cube_content().classifier,
                &procedure,
            );
            procedures.push(procedure);
            staged.push((addition, accepted, name, mesh, realization));
        }
        let next_field = BoxField::new(procedures)
            .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
        {
            let mut world = self.app.world_mut();
            *world
                .entity_mut(field_entity)
                .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
                .expect("preflight found Box Field") = FieldRepresentation::new(
                FieldInstance::new(FieldId::new(BoxField::DEFINITION_ID), next_field),
            );
            for (addition, accepted, name, mesh, realization) in staged {
                if addition.spawn_logical {
                    world.spawn((
                        Phenomenon::<Cube>::new(addition.phenomenon),
                        CubeName(addition.name.clone()),
                    ));
                }
                world
                    .get_resource_mut::<CubeRuntimeTopology>()
                    .expect("cube app installs runtime topology")
                    .register_realization_chart(
                        addition.realization,
                        RuntimeCubeChart {
                            id: addition.chart_id,
                            scale: addition.scale,
                            name: addition.name.clone(),
                            local_center: addition.center,
                            local_half_extent: addition.half_extent,
                        },
                    );
                world.spawn((realization, name, mesh));
                world.spawn((
                    RealizationSubject(addition.realization),
                    AcceptedSemanticState::new(accepted),
                ));
            }
        }
        // Explicit runtime creation changes the observed field and geometry.
        // It is not a recursive-generation root, but the current view must be
        // serviced again so stale residency decisions are not reused.
        surface_chunks::clear(self);
        Ok(())
    }
}
