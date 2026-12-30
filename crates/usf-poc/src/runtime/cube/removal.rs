use super::*;

impl PocUniverseState {
    pub(super) fn remove_realization(&mut self, id: RealizationId) -> Result<(), RuntimeError> {
        self.remove_realizations(&[id])
    }

    fn remove_realizations(&mut self, ids: &[RealizationId]) -> Result<(), RuntimeError> {
        if ids.is_empty() {
            return Ok(());
        }
        let wanted = ids.iter().copied().collect::<BTreeSet<_>>();
        let world = self.app.world();
        let mut realizations = BTreeMap::new();
        let mut realization_entities = BTreeMap::new();
        let mut semantic_entities = BTreeMap::new();
        let mut logical_entities = BTreeMap::new();
        let mut remaining_phenomena = BTreeSet::new();
        for entity in world.entities() {
            let reference = world.entity(entity);
            if let Some(realization) = reference.get::<CubeRealization, TableStorage>() {
                if wanted.contains(&realization.id) {
                    realizations.insert(realization.id, realization.clone());
                    realization_entities.insert(realization.id, entity);
                } else {
                    remaining_phenomena.insert(realization.phenomenon);
                }
            }
            if let Some(subject) = reference.get::<RealizationSubject, TableStorage>() {
                if wanted.contains(&subject.0) {
                    semantic_entities.insert(subject.0, entity);
                }
            }
            if let Some(phenomenon) = reference.get::<Phenomenon<Cube>, TableStorage>() {
                logical_entities.insert(phenomenon.id(), entity);
            }
        }
        for id in ids {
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
        let mut field_updates = Vec::new();
        for (scale, procedure_ids) in procedures_by_scale {
            let entity = field_entity(&world, scale).ok_or_else(|| {
                RuntimeError(format!(
                    "Box Field is unavailable at scale {}",
                    scale.label()
                ))
            })?;
            let field_entity = world.entity(entity);
            let field = field_entity
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .ok_or_else(|| RuntimeError("Box Field representation is unavailable".into()))?;
            let procedures = field
                .representation()
                .procedures()
                .iter()
                .filter(|procedure| !procedure_ids.contains(&procedure.id))
                .cloned()
                .collect();
            let next = BoxField::new(procedures)
                .map_err(|error| RuntimeError(format!("Box Field update failed: {error:?}")))?;
            field_updates.push((entity, next));
        }
        let removed_logical = removed_phenomena
            .into_iter()
            .filter(|phenomenon| !remaining_phenomena.contains(phenomenon))
            .collect::<BTreeSet<_>>();
        let mut entities = realization_entities.values().copied().collect::<Vec<_>>();
        entities.extend(semantic_entities.values().copied());
        entities.extend(
            removed_logical
                .iter()
                .filter_map(|id| logical_entities.get(id).copied()),
        );
        entities.sort_unstable_by_key(|entity| entity.to_bits());
        entities.dedup();

        {
            let mut world = self.app.world_mut();
            for (entity, field) in field_updates {
                *world
                    .entity_mut(entity)
                    .get_mut::<FieldRepresentation<BoxField>, TableStorage>()
                    .expect("preflight found Box Field") = FieldRepresentation::new(
                    FieldInstance::new(FieldId::new(BoxField::DEFINITION_ID), field),
                );
            }
            for entity in entities {
                world.despawn(entity);
            }
            world
                .get_resource_mut::<CubeRuntimeTopology>()
                .expect("cube app installs runtime topology")
                .remove_realizations(&wanted);
        }
        surface_chunks::clear(self);
        Ok(())
    }

    pub(super) fn remove_phenomenon(&mut self, id: PhenomenonId) -> Result<(), RuntimeError> {
        let ids = self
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
        self.remove_realizations(&ids)
    }
}
