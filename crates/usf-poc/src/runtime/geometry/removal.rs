use std::sync::Arc;

use super::*;

impl PocUniverseState {
    /// Apply an explicit runtime removal. Generated content needs a tombstone,
    /// otherwise its still-active parent recipe would recreate it immediately.
    pub(super) fn remove_realization(&mut self, id: RealizationId) -> Result<(), RuntimeError> {
        self.remove_realizations(&[id], true)
    }

    pub(super) fn remove_realizations(
        &mut self,
        roots: &[RealizationId],
        suppress_roots: bool,
    ) -> Result<(), RuntimeError> {
        if roots.is_empty() {
            return Ok(());
        }
        let streaming = self.generation_state();
        let mut children_by_parent = BTreeMap::<RealizationId, Vec<RealizationId>>::new();
        for (&child, &parent) in streaming.generated_parent.iter() {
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
        let mut fields = BTreeMap::<PocScale, usf_ecs::Entity>::new();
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
            if reference
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .is_some()
            {
                let scale = reference
                    .get::<PocScaleMembership, TableStorage>()
                    .map(|membership| membership.0)
                    .or_else(|| {
                        reference
                            .get::<CubeRealization, TableStorage>()
                            .map(|realization| realization.scale)
                    });
                if let Some(scale) = scale {
                    fields.entry(scale).or_insert(entity);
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
            let entity = fields.get(&scale).ok_or_else(|| {
                RuntimeError(format!(
                    "Box Field is unavailable at scale {}",
                    scale.label()
                ))
            })?;
            let procedures = world
                .entity(*entity)
                .get::<FieldRepresentation<BoxField>, TableStorage>()
                .expect("Field entity was indexed from this World")
                .representation()
                .procedures()
                .iter()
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
            Arc::make_mut(&mut next_streaming.suppressed).extend(
                roots
                    .iter()
                    .filter(|id| next_streaming.generated_parent.contains_key(id))
                    .copied(),
            );
        }
        Arc::make_mut(&mut next_streaming.generated_parent)
            .retain(|child, parent| !removed.contains(child) && !removed.contains(parent));
        Arc::make_mut(&mut next_streaming.expandable).retain(|id, _| !removed.contains(id));
        Arc::make_mut(&mut next_streaming.edited_realizations).retain(|id| !removed.contains(id));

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

        let mut world = self.app.world_mut();
        let mut topology = world
            .get_resource_mut::<CubeRuntimeTopology>()
            .expect("cube app installs runtime topology");
        topology.remove_realizations(&removed, &removed_logical);
        drop(topology);
        world.insert_resource(next_streaming);
        if let Some(mut presentation) = world.get_resource_mut::<CubePresentationState>() {
            if let Some(visible) = &mut presentation.presentation_visible {
                Arc::make_mut(visible).retain(|id| !removed.contains(id));
            }
            presentation.pending_view_service = None;
            presentation.last_view_service = None;
        }
        Ok(())
    }

    pub(super) fn generated_descendants(
        &self,
        parent: RealizationId,
    ) -> Result<BTreeSet<RealizationId>, RuntimeError> {
        let streaming = self.generation_state();
        let mut children_by_parent = BTreeMap::<RealizationId, Vec<RealizationId>>::new();
        for (&child, &owner) in streaming.generated_parent.iter() {
            children_by_parent.entry(owner).or_default().push(child);
        }
        let mut pending = vec![parent];
        let mut visited = BTreeSet::new();
        let mut descendants = BTreeSet::new();
        while let Some(owner) = pending.pop() {
            if !visited.insert(owner) {
                continue;
            }
            if let Some(children) = children_by_parent.get(&owner) {
                for child in children {
                    if streaming.edited_realizations.contains(child) {
                        return Err(RuntimeError(
                            "cannot revise generated parent geometry while a descendant has an accepted runtime edit".into(),
                        ));
                    }
                    descendants.insert(*child);
                    pending.push(*child);
                }
            }
        }
        Ok(descendants)
    }

    pub(super) fn remove_phenomenon(&mut self, id: PhenomenonId) -> Result<(), RuntimeError> {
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
}
