//! Authored one-to-many entity relationships.
//!
//! A source component stores one target identity. A target component stores
//! the reverse source identities in [`RelationshipSources`]. Component
//! lifecycle hooks keep those two sides coherent when source components are
//! inserted, replaced, or removed. The private component carrier implements
//! Bevy's relationship traits, while authored payloads use USF-owned types.

use crate::{
    Commands, ComponentHookContext, ComponentType, DeferredWorld, Entity, EntityCommands,
    EntityMut, Storage, WorldMut, WorldRef,
};

/// A relationship from one entity to another.
///
/// Derive this contract with `#[relationship(relationship_target = Target)]`.
/// The marked entity field is the relationship's target and must be the
/// payload's only field in this first authored relationship surface.
pub trait Relationship: ComponentType {
    type Target: RelationshipTarget<Source = Self>;
    const ALLOW_SELF_REFERENTIAL: bool = false;

    fn target(&self) -> Entity;
    fn from_target(entity: Entity) -> Self;
    /// Change the target without running lifecycle hooks.
    ///
    /// Direct use can desynchronize the reverse relationship. Replace the
    /// component through a world or entity command instead, so discard and
    /// insert hooks update both sides.
    #[doc(hidden)]
    fn set_target(&mut self, entity: Entity);
}

/// The reverse side of an authored one-to-many relationship.
///
/// Derive this contract with `#[relationship_target(relationship = Source)]`.
/// Its sole payload field must be [`RelationshipSources`]. The collection is
/// maintained by relationship lifecycle hooks and should not be edited.
pub trait RelationshipTarget: ComponentType {
    type Source: Relationship<Target = Self>;
    const LINKED_SPAWN: bool = false;

    #[doc(hidden)]
    fn sources(&self) -> &RelationshipSources;
    #[doc(hidden)]
    fn sources_mut(&mut self) -> &mut RelationshipSources;
    #[doc(hidden)]
    fn from_sources(sources: RelationshipSources) -> Self;
}

/// The reverse index stored by a relationship target.
///
/// It exposes only USF entity identities. The collection is maintained by
/// lifecycle hooks and is read-only to content. Keep the payload field of a
/// derived target private; arbitrary mutation can bypass those hooks.
#[derive(Clone, Default)]
pub struct RelationshipSources {
    entities: Vec<bevy_ecs::entity::Entity>,
}

impl RelationshipSources {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = Entity> + '_ {
        self.entities.iter().copied().map(Entity::from_backend)
    }
}

impl crate::MapEntities for RelationshipSources {
    fn map_entities<M: crate::EntityMapper>(&mut self, mapper: &mut M) {
        for entity in &mut self.entities {
            *entity = mapper.get_mapped(Entity::from_backend(*entity)).backend();
        }
    }
}

impl bevy_ecs::relationship::RelationshipSourceCollection for RelationshipSources {
    type SourceIter<'a> = core::iter::Copied<core::slice::Iter<'a, bevy_ecs::entity::Entity>>;

    fn new() -> Self {
        Self::default()
    }

    fn with_capacity(capacity: usize) -> Self {
        Self {
            entities: Vec::with_capacity(capacity),
        }
    }

    fn reserve(&mut self, additional: usize) {
        self.entities.reserve(additional);
    }

    fn add(&mut self, entity: bevy_ecs::entity::Entity) -> bool {
        if self.entities.contains(&entity) {
            return false;
        }
        self.entities.push(entity);
        true
    }

    fn remove(&mut self, entity: bevy_ecs::entity::Entity) -> bool {
        if let Some(index) = self
            .entities
            .as_slice()
            .iter()
            .position(|current| *current == entity)
        {
            self.entities.remove(index);
            true
        } else {
            false
        }
    }

    fn iter(&self) -> Self::SourceIter<'_> {
        self.entities.as_slice().iter().copied()
    }

    fn len(&self) -> usize {
        self.entities.len()
    }

    fn clear(&mut self) {
        self.entities.clear();
    }

    fn shrink_to_fit(&mut self) {
        self.entities.shrink_to_fit();
    }

    fn extend_from_iter(&mut self, entities: impl IntoIterator<Item = bevy_ecs::entity::Entity>) {
        self.entities.extend(entities);
    }
}

impl core::fmt::Debug for RelationshipSources {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.debug_list().entries(self.iter()).finish()
    }
}

/// Maintain the reverse index when a derived source relationship is inserted.
#[doc(hidden)]
pub fn source_insert<T, Target, S>(world: DeferredWorld<'_>, context: ComponentHookContext)
where
    T: Relationship<Target = Target>,
    Target: RelationshipTarget<Source = T>,
    S: Storage,
{
    <crate::Component<T, S> as bevy_ecs::relationship::Relationship>::on_insert(
        world.into_backend(),
        context.backend(),
    );
}

/// Remove the reverse entry before a source relationship is replaced or removed.
#[doc(hidden)]
pub fn source_discard<T, Target, S>(world: DeferredWorld<'_>, context: ComponentHookContext)
where
    T: Relationship<Target = Target>,
    Target: RelationshipTarget<Source = T>,
    S: Storage,
{
    <crate::Component<T, S> as bevy_ecs::relationship::Relationship>::on_discard(
        world.into_backend(),
        context.backend(),
    );
}

/// Removing a target relationship removes its source relationships.
#[doc(hidden)]
pub fn target_discard<Target, S>(world: DeferredWorld<'_>, context: ComponentHookContext)
where
    Target: RelationshipTarget,
    Target::Source: Relationship<Target = Target>,
    S: Storage,
{
    <crate::Component<Target, S> as bevy_ecs::relationship::RelationshipTarget>::on_discard(
        world.into_backend(),
        context.backend(),
    );
}

/// Despawn source entities when a linked target is despawned.
#[doc(hidden)]
pub fn target_despawn<Target, S>(world: DeferredWorld<'_>, context: ComponentHookContext)
where
    Target: RelationshipTarget,
    Target::Source: Relationship<Target = Target>,
    S: Storage,
{
    <crate::Component<Target, S> as bevy_ecs::relationship::RelationshipTarget>::on_despawn(
        world.into_backend(),
        context.backend(),
    );
}

impl WorldRef<'_> {
    /// Return the target assigned to a source entity, if the relationship is
    /// present. The default table-storage form mirrors the default component
    /// insertion path.
    pub fn related_to<R: Relationship>(&self, source: Entity) -> Option<Entity> {
        self.related_to_with_storage::<R, crate::TableStorage>(source)
    }

    /// Return the target assigned to a source entity for a chosen storage.
    pub fn related_to_with_storage<R: Relationship, S: Storage>(
        &self,
        source: Entity,
    ) -> Option<Entity> {
        self.inner
            .get::<crate::Component<R, S>>(source.backend())
            .map(|relationship| relationship.0.target())
    }

    /// Iterate over source entities related to a target. The target's reverse
    /// relationship component must be present in the default table storage.
    pub fn related<R: Relationship>(&self, target: Entity) -> impl Iterator<Item = Entity> + '_ {
        self.related_with_storage::<R, crate::TableStorage>(target)
    }

    /// Iterate over source entities related to a target for a chosen storage.
    pub fn related_with_storage<R: Relationship, S: Storage>(
        &self,
        target: Entity,
    ) -> impl Iterator<Item = Entity> + '_ {
        self.inner
            .get::<crate::Component<R::Target, S>>(target.backend())
            .into_iter()
            .flat_map(|relationship| relationship.0.sources().iter())
    }

    /// Return the parent assigned to an entity in the built-in hierarchy.
    pub fn parent_of(&self, child: Entity) -> Option<Entity> {
        self.inner
            .get::<bevy_ecs::hierarchy::ChildOf>(child.backend())
            .map(|parent| Entity::from_backend(parent.parent()))
    }

    /// Iterate over the children of an entity in the built-in hierarchy.
    pub fn children_of(&self, parent: Entity) -> impl Iterator<Item = Entity> + '_ {
        self.inner
            .get::<bevy_ecs::hierarchy::Children>(parent.backend())
            .into_iter()
            .flat_map(|children| children.iter().copied())
            .map(Entity::from_backend)
    }
}

impl WorldMut<'_> {
    /// Relate each listed source entity to this target through the default
    /// table-storage carrier. Returns `false` if the target or any source is
    /// not currently present in this world.
    pub fn add_related<R: Relationship>(&mut self, target: Entity, sources: &[Entity]) -> bool {
        self.add_related_with_storage::<R, crate::TableStorage>(target, sources)
    }

    /// Relate each listed source entity to this target using a chosen storage
    /// carrier. Source and target carriers always use the same storage.
    pub fn add_related_with_storage<R: Relationship, S: Storage>(
        &mut self,
        target: Entity,
        sources: &[Entity],
    ) -> bool {
        if !self.contains_entity(target)
            || sources.iter().any(|source| !self.contains_entity(*source))
        {
            return false;
        }
        let sources = sources
            .iter()
            .map(|entity| entity.backend())
            .collect::<Vec<_>>();
        self.inner
            .entity_mut(target.backend())
            .add_related::<crate::Component<R, S>>(&sources);
        true
    }

    /// Attach an existing entity as a child. Returns false if either identity
    /// is not present in this world. Despawning a parent also despawns its
    /// hierarchy descendants, matching the built-in relationship semantics.
    pub fn add_child(&mut self, parent: Entity, child: Entity) -> bool {
        if !self.contains_entity(parent) || !self.contains_entity(child) {
            return false;
        }
        self.inner
            .entity_mut(parent.backend())
            .add_child(child.backend());
        true
    }

    /// Detach an entity from its parent without despawning it.
    pub fn detach_child(&mut self, parent: Entity, child: Entity) -> bool {
        if !self.contains_entity(parent) || !self.contains_entity(child) {
            return false;
        }
        self.inner
            .entity_mut(parent.backend())
            .detach_child(child.backend());
        true
    }
}

impl EntityMut<'_> {
    pub fn add_child(&mut self, child: Entity) -> &mut Self {
        self.inner.add_child(child.backend());
        self
    }

    pub fn detach_child(&mut self, child: Entity) -> &mut Self {
        self.inner.detach_child(child.backend());
        self
    }
}

impl EntityMut<'_> {
    /// Relate each listed source entity to this target through the default
    /// table-storage carrier.
    pub fn add_related<R: Relationship>(&mut self, sources: &[Entity]) -> &mut Self {
        self.add_related_with_storage::<R, crate::TableStorage>(sources)
    }

    /// Storage-explicit form of [`EntityMut::add_related`].
    pub fn add_related_with_storage<R: Relationship, S: Storage>(
        &mut self,
        sources: &[Entity],
    ) -> &mut Self {
        let sources = sources
            .iter()
            .map(|entity| entity.backend())
            .collect::<Vec<_>>();
        self.inner.add_related::<crate::Component<R, S>>(&sources);
        self
    }
}

impl EntityCommands<'_, '_, '_> {
    /// Queue relations from each listed source entity to this target through
    /// the default table-storage carrier.
    pub fn add_related<R: Relationship>(&mut self, sources: &[Entity]) -> &mut Self {
        self.add_related_with_storage::<R, crate::TableStorage>(sources)
    }

    /// Storage-explicit form of [`EntityCommands::add_related`].
    pub fn add_related_with_storage<R: Relationship, S: Storage>(
        &mut self,
        sources: &[Entity],
    ) -> &mut Self {
        let sources = sources
            .iter()
            .map(|entity| entity.backend())
            .collect::<Vec<_>>();
        self.commands
            .inner
            .entity(self.entity.backend())
            .add_related::<crate::Component<R, S>>(&sources);
        self
    }
}

impl Commands<'_, '_> {
    /// Queue a parent-child relationship; the target entity becomes parent.
    pub fn add_child(&mut self, parent: Entity, child: Entity) {
        self.inner
            .entity(parent.backend())
            .add_child(child.backend());
    }

    /// Queue removal of a parent-child relationship without despawning either
    /// entity.
    pub fn detach_child(&mut self, parent: Entity, child: Entity) {
        self.inner
            .entity(parent.backend())
            .detach_child(child.backend());
    }
}

impl EntityCommands<'_, '_, '_> {
    pub fn add_child(&mut self, child: Entity) -> &mut Self {
        self.commands.add_child(self.entity, child);
        self
    }

    pub fn detach_child(&mut self, child: Entity) -> &mut Self {
        self.commands.detach_child(self.entity, child);
        self
    }
}
