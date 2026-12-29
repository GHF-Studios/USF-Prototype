use super::*;

impl CubeUniverseState {
    pub(super) fn add_realization(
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

    pub(super) fn add_realization_with_id(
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

    pub(super) fn add_realization_with_field_entity(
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

    pub(super) fn add_realizations_with_field_entity(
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
            let next_state = host_install::classify(&procedure);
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
            streaming.pending_view_service = None;
            streaming.last_view_service = None;
        }
        self.spatial_chart_mappings.retain(|mapping| {
            !added_realizations.contains(&mapping.source)
                && !added_realizations.contains(&mapping.target)
        });
        Ok(())
    }
}
