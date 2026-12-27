use crate::{
    BackendCommandsExt, Bundle, Commands, Component, ComponentMut, ComponentRef, ComponentType,
    Entity, EntityEvent, Event, MutableQueryData, QueryData, QueryFilter, QueryState,
    ReadQueryState, Resource, Storage, System, TableStorage, WorldLocalResourceMut,
    WorldResourceMut, WorldResourceRef,
};
use std::collections::HashSet;

/// Restricted world access available during component lifecycle callbacks.
pub struct DeferredWorld<'w> {
    inner: bevy_ecs::world::DeferredWorld<'w>,
}

impl<'w> DeferredWorld<'w> {
    pub(crate) fn new(inner: bevy_ecs::world::DeferredWorld<'w>) -> Self {
        Self { inner }
    }

    pub(crate) fn into_backend(self) -> bevy_ecs::world::DeferredWorld<'w> {
        self.inner
    }

    pub fn get_mut<T: ComponentType, S: Storage>(
        &mut self,
        entity: Entity,
    ) -> Option<ComponentMut<'_, T, S>> {
        self.inner
            .get_mut::<Component<T, S>>(entity.backend())
            .map(ComponentMut::new)
    }

    /// Read a component payload from the entity currently in a lifecycle hook.
    pub fn get<T: ComponentType, S: Storage>(&self, entity: Entity) -> Option<&T> {
        self.inner
            .get::<Component<T, S>>(entity.backend())
            .map(|component| component.as_inner())
    }

    pub fn contains_entity(&self, entity: Entity) -> bool {
        self.inner.get_entity(entity.backend()).is_ok()
    }

    pub fn get_resource_mut<T: Send + Sync + 'static>(
        &mut self,
    ) -> Option<WorldResourceMut<'_, T>> {
        self.inner
            .get_resource_mut::<Resource<T>>()
            .map(WorldResourceMut::new)
    }

    pub fn commands(&mut self) -> Commands<'_, '_> {
        self.inner.commands().usf_commands()
    }

    pub fn trigger<T: Send + Sync + 'static>(&mut self, value: T) {
        self.inner.trigger(Event::new(value));
    }
}

/// Stable USF context for a component lifecycle callback.
#[derive(Debug, Clone, Copy)]
pub struct ComponentHookContext {
    entity: Entity,
    backend: bevy_ecs::lifecycle::HookContext,
}

impl PartialEq for ComponentHookContext {
    fn eq(&self, other: &Self) -> bool {
        self.entity == other.entity
    }
}

impl Eq for ComponentHookContext {}

impl ComponentHookContext {
    pub(crate) fn new(backend: bevy_ecs::lifecycle::HookContext) -> Self {
        Self {
            entity: Entity::from_backend(backend.entity),
            backend,
        }
    }

    pub fn entity(self) -> Entity {
        self.entity
    }

    pub(crate) fn backend(self) -> bevy_ecs::lifecycle::HookContext {
        self.backend
    }
}

/// Read-only access to a USF ECS world.
pub struct WorldRef<'w> {
    pub(crate) inner: &'w bevy_ecs::world::World,
}

impl<'w> WorldRef<'w> {
    fn new(inner: &'w bevy_ecs::world::World) -> Self {
        Self { inner }
    }

    /// Attempt to create persistent read-only query state without registering
    /// missing component types. Returns `None` when the world lacks a required
    /// query registration.
    pub fn try_query<D: QueryData<TableStorage>>(&self) -> Option<ReadQueryState<D>> {
        ReadQueryState::try_new(self)
    }

    /// Filtered form of [`try_query`](Self::try_query).
    pub fn try_query_filtered<D, F>(&self) -> Option<ReadQueryState<D, TableStorage, F>>
    where
        D: QueryData<TableStorage>,
        F: QueryFilter,
    {
        ReadQueryState::try_new(self)
    }
    pub fn entity_count(&self) -> u32 {
        self.inner.entity_count()
    }
    /// Whether this storage-specific component type has been registered.
    pub fn is_component_registered<T: ComponentType, S: Storage>(&self) -> bool {
        self.inner.component_id::<Component<T, S>>().is_some()
    }
    /// Inspect derive-authored and runtime-registered USF callbacks for this
    /// component type. Backend-internal hooks are not observable here.
    pub fn component_hooks<T: ComponentType, S: Storage>(&self) -> crate::ComponentHookInspection {
        use crate::ComponentHookKind as Kind;
        let runtime = |kind| {
            self.inner
                .get_resource::<Resource<crate::component::ComponentHookRegistry>>()
                .map(|registry| registry.0.count::<T, S>(kind))
                .unwrap_or_default()
        };
        crate::ComponentHookInspection {
            component_registered: self.is_component_registered::<T, S>(),
            on_add: crate::ComponentHookSlot {
                derive_authored: T::ON_ADD.is_some(),
                runtime_registered: runtime(Kind::Add),
            },
            on_insert: crate::ComponentHookSlot {
                derive_authored: T::ON_INSERT.is_some(),
                runtime_registered: runtime(Kind::Insert),
            },
            on_discard: crate::ComponentHookSlot {
                derive_authored: T::ON_DISCARD.is_some(),
                runtime_registered: runtime(Kind::Discard),
            },
            on_remove: crate::ComponentHookSlot {
                derive_authored: T::ON_REMOVE.is_some(),
                runtime_registered: runtime(Kind::Remove),
            },
            on_despawn: crate::ComponentHookSlot {
                derive_authored: T::ON_DESPAWN.is_some(),
                runtime_registered: runtime(Kind::Despawn),
            },
        }
    }
    /// Whether a resource type has been registered, whether or not a value is
    /// currently present in the world.
    pub fn is_resource_registered<T: Send + Sync + 'static>(&self) -> bool {
        self.inner.component_id::<Resource<T>>().is_some()
    }
    pub fn contains_entity(&self, entity: Entity) -> bool {
        self.inner.get_entity(entity.backend()).is_ok()
    }
    /// Fetch read access to an entity, panicking if the identity is stale.
    pub fn entity(&self, entity: Entity) -> EntityRef<'_> {
        EntityRef {
            inner: self.inner.entity(entity.backend()),
        }
    }
    /// Fetch read access without panicking when the identity is stale.
    pub fn get_entity(&self, entity: Entity) -> Result<EntityRef<'_>, EntityNotSpawned> {
        self.inner
            .get_entity(entity.backend())
            .map(|inner| EntityRef { inner })
            .map_err(|_| EntityNotSpawned { entity })
    }
    pub fn entities(&self) -> impl Iterator<Item = Entity> + '_ {
        self.inner
            .iter_entities()
            .map(|entity| Entity::from_backend(entity.id()))
    }
    pub fn get<T: ComponentType, S: Storage>(&self, entity: Entity) -> Option<&T> {
        self.inner
            .get::<Component<T, S>>(entity.backend())
            .map(|value| &value.0)
    }
    pub fn get_resource<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.inner
            .get_resource::<Resource<T>>()
            .map(|value| &value.0)
    }
    /// Fetch shared resource access with change-detection state.
    pub fn get_resource_ref<T: Send + Sync + 'static>(&self) -> Option<WorldResourceRef<'_, T>> {
        self.inner
            .get_resource_ref::<Resource<T>>()
            .map(WorldResourceRef::new)
    }
    pub fn contains_resource<T: Send + Sync + 'static>(&self) -> bool {
        self.inner.contains_resource::<Resource<T>>()
    }
    pub fn get_local_resource<T: 'static>(&self) -> Option<&T> {
        self.inner.get_non_send::<T>()
    }
    pub fn contains_local_resource<T: 'static>(&self) -> bool {
        self.inner.get_non_send::<T>().is_some()
    }
}

/// Mutable access to a USF ECS world.
pub struct WorldMut<'w> {
    pub(crate) inner: &'w mut bevy_ecs::world::World,
}

impl<'w> WorldMut<'w> {
    fn new(inner: &'w mut bevy_ecs::world::World) -> Self {
        Self { inner }
    }

    pub(crate) fn from_backend(inner: &'w mut bevy_ecs::world::World) -> Self {
        Self::new(inner)
    }

    /// Register a component payload as a default query filter. Entities with
    /// the component are omitted from queries unless the query explicitly
    /// mentions it. Register this before any affected queries are initialized.
    pub fn register_disabling_component<T: ComponentType, S: Storage>(&mut self) {
        self.inner.register_disabling_component::<Component<T, S>>();
    }

    /// Creates deferred access tied to this exclusive world borrow. Changes
    /// queued through it are applied by the world's normal flush path.
    pub fn deferred(&mut self) -> DeferredWorld<'_> {
        DeferredWorld::new(bevy_ecs::world::DeferredWorld::from(&mut *self.inner))
    }

    /// Borrow the current world through its read-only view.
    pub fn as_ref(&self) -> WorldRef<'_> {
        WorldRef::new(self.inner)
    }

    /// Create persistent query state for manual world access. The query may
    /// fetch mutable values later through `QueryState::iter_mut` or read-only
    /// values through `QueryState::iter`.
    pub fn query<D: MutableQueryData<TableStorage>>(&mut self) -> QueryState<D> {
        QueryState::new(self)
    }

    /// Filtered form of [`query`](Self::query).
    pub fn query_filtered<D, F>(&mut self) -> QueryState<D, TableStorage, F>
    where
        D: MutableQueryData<TableStorage>,
        F: QueryFilter,
    {
        QueryState::new(self)
    }

    /// Create a query state for a non-default component storage policy.
    pub fn query_with_storage<D, S: Storage>(&mut self) -> QueryState<D, S>
    where
        D: MutableQueryData<S>,
    {
        QueryState::new(self)
    }

    /// Storage-explicit filtered form of [`query_with_storage`](Self::query_with_storage).
    pub fn query_filtered_with_storage<D, S, F>(&mut self) -> QueryState<D, S, F>
    where
        S: Storage,
        D: MutableQueryData<S>,
        F: QueryFilter,
    {
        QueryState::new(self)
    }
    /// Run periodic change-detection maintenance when due and return its
    /// world-issued token for manually managed systems.
    pub fn check_change_ticks(&mut self) -> Option<crate::CheckChangeTicks> {
        self.inner
            .check_change_ticks()
            .map(crate::CheckChangeTicks::from_backend)
    }
    pub fn entity_count(&self) -> u32 {
        self.inner.entity_count()
    }
    /// Register the selected storage-specific component type without adding a
    /// value to any entity. Table and sparse storage are distinct registrations.
    pub fn register_component<T: ComponentType, S: Storage>(&mut self) {
        self.inner.register_component::<Component<T, S>>();
    }
    /// Add a component lifecycle callback at runtime. The component must opt
    /// in with `#[component(runtime_hooks)]` so the carrier installs its USF
    /// dispatcher before this callback is registered.
    pub fn register_component_hook<T: ComponentType, S: Storage>(
        &mut self,
        kind: crate::ComponentHookKind,
        hook: crate::ComponentHook,
    ) -> Result<(), crate::ComponentHookRegistrationError> {
        if !T::RUNTIME_HOOKS {
            return Err(crate::ComponentHookRegistrationError::RuntimeHooksNotEnabled);
        }
        self.register_component::<T, S>();
        if self
            .inner
            .get_resource::<Resource<crate::component::ComponentHookRegistry>>()
            .is_none()
        {
            self.inner.insert_resource(Resource::new(
                crate::component::ComponentHookRegistry::default(),
            ));
        }
        self.inner
            .resource_mut::<Resource<crate::component::ComponentHookRegistry>>()
            .0
            .register::<T, S>(kind, hook);
        Ok(())
    }
    /// Require one component payload whenever another is inserted. Register
    /// this before the requiring component is used in the world.
    pub fn register_required_components<T, R>(&mut self)
    where
        T: ComponentType,
        R: ComponentType + Default,
    {
        self.register_required_components_with::<T, R>(R::default);
    }
    /// Register a required payload with a content-authored constructor.
    /// Registration must happen before the requiring component is first used.
    pub fn register_required_components_with<T, R>(&mut self, constructor: impl Fn() -> R + 'static)
    where
        T: ComponentType,
        R: ComponentType,
    {
        self.register_required_components_with_storage::<T, TableStorage, R, TableStorage>(
            constructor,
        );
    }
    /// Storage-explicit form of required-component registration.
    pub fn register_required_components_with_storage<T, TS, R, RS>(
        &mut self,
        constructor: impl Fn() -> R + 'static,
    ) where
        T: ComponentType,
        TS: Storage,
        R: ComponentType,
        RS: Storage,
    {
        self.inner
            .register_required_components_with::<Component<T, TS>, Component<R, RS>>(move || {
                Component::with_storage(constructor())
            });
    }
    /// Register a resource type without inserting a value.
    pub fn register_resource<T: Send + Sync + 'static>(&mut self) {
        self.inner.register_component::<Resource<T>>();
    }
    /// Whether this storage-specific component type has been registered.
    pub fn is_component_registered<T: ComponentType, S: Storage>(&self) -> bool {
        self.inner.component_id::<Component<T, S>>().is_some()
    }
    /// Whether a resource type has been registered, whether or not a value is
    /// currently present in the world.
    pub fn is_resource_registered<T: Send + Sync + 'static>(&self) -> bool {
        self.inner.component_id::<Resource<T>>().is_some()
    }
    /// Apply queued structural changes that have reached the world command queue.
    pub fn flush(&mut self) {
        self.inner.flush();
    }

    /// Register a system in this world for later push-driven execution.
    ///
    /// Each call stores an independent system instance. Its local state
    /// persists between calls to [`WorldMut::run_system`] or
    /// [`WorldMut::run_system_with`].
    pub fn register_system<I, O, M, S>(&mut self, system: S) -> crate::SystemId<I, O>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: 'static,
        S: crate::IntoSystem<I, O, M> + 'static,
    {
        let id = self.inner.register_system(system);
        crate::SystemId::new(Entity::from_backend(id.entity()))
    }

    /// Register a system with a strong handle that queues cleanup when its
    /// final clone is dropped. In an app, the standard final schedule removes
    /// abandoned registrations; standalone worlds should run their normal
    /// registered-system cleanup mechanism before relying on reclamation.
    pub fn register_tracked_system<I, O, M, S>(&mut self, system: S) -> crate::SystemHandle<I, O>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: 'static,
        S: crate::IntoSystem<I, O, M> + 'static,
    {
        crate::SystemHandle::new(self.inner.register_tracked_system(system))
    }

    /// Process systems whose final strong handle was dropped. App's standard
    /// `Last` schedule does this automatically; standalone worlds can call
    /// this method at a chosen maintenance point.
    pub fn cleanup_dropped_systems(&mut self) {
        let _ = self.run_system_once(crate::__private::despawn_unused_registered_systems);
    }

    /// Convert, initialize, and run a fresh system instance once. Its local
    /// system state is discarded after the call; use [`register_system`](Self::register_system)
    /// when state must persist across runs.
    pub fn run_system_once<O, M, S>(&mut self, system: S) -> Result<O, crate::SystemRunError>
    where
        S: crate::IntoSystem<(), O, M>,
    {
        self.run_system_once_with(system, ())
    }

    /// Convert, initialize, and run a fresh system instance once with caller
    /// input. Its local system state is discarded after the call.
    pub fn run_system_once_with<I, O, M, S>(
        &mut self,
        system: S,
        input: <I as crate::SystemInput>::Inner<'_>,
    ) -> Result<O, crate::SystemRunError>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        S: crate::IntoSystem<I, O, M>,
    {
        let mut system = <S as crate::IntoSystem<I, O, M>>::into_system(system);
        system.initialize(self);
        system.run(input, self).map_err(crate::SystemRunError::new)
    }

    /// Register a zero-sized system type once per world. Repeated registration
    /// of the same system type returns the same identity and retains its state.
    /// Capturing closures and function pointers are rejected by the backend;
    /// pass changing values as system inputs instead.
    pub fn register_system_cached<I, O, M, S>(&mut self, system: S) -> crate::SystemId<I, O>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: 'static,
        S: crate::IntoSystem<I, O, M> + 'static,
    {
        let id = self.inner.register_system_cached(system);
        crate::SystemId::new(Entity::from_backend(id.entity()))
    }

    /// Run a registered system that takes no caller-supplied input.
    pub fn run_system<O: 'static>(
        &mut self,
        id: impl Into<crate::SystemId<(), O>>,
    ) -> Result<O, crate::RegisteredSystemError<(), O>> {
        self.run_system_with(id.into(), ())
    }

    /// Run a registered system with a caller-supplied value.
    pub fn run_system_with<I, O>(
        &mut self,
        id: impl Into<crate::SystemId<I, O>>,
        input: <I as crate::SystemInput>::Inner<'_>,
    ) -> Result<O, crate::RegisteredSystemError<I, O>>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: 'static,
    {
        let backend_id = id.into().backend();
        self.inner
            .run_system_with(backend_id, input)
            .map_err(crate::RegisteredSystemError::new)
    }

    /// Run a cached zero-sized, no-input system, registering it on first use.
    pub fn run_system_cached<O, M, S>(
        &mut self,
        system: S,
    ) -> Result<O, crate::RegisteredSystemError<(), O>>
    where
        O: 'static,
        S: crate::IntoSystem<(), O, M> + 'static,
    {
        self.inner
            .run_system_cached(system)
            .map_err(crate::RegisteredSystemError::new)
    }

    /// Run a cached zero-sized system with caller input, registering it on
    /// first use. The system instance and its local state are retained by the
    /// world between calls.
    pub fn run_system_cached_with<I, O, M, S>(
        &mut self,
        system: S,
        input: <I as crate::SystemInput>::Inner<'_>,
    ) -> Result<O, crate::RegisteredSystemError<I, O>>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: 'static,
        S: crate::IntoSystem<I, O, M> + 'static,
    {
        self.inner
            .run_system_cached_with(system, input)
            .map_err(crate::RegisteredSystemError::new)
    }

    /// Remove a registered system and return its stateful executable.
    pub fn unregister_system<I, O>(
        &mut self,
        id: crate::SystemId<I, O>,
    ) -> Result<crate::RemovedSystem<I, O>, crate::RegisteredSystemError<I, O>>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        O: 'static,
    {
        self.inner
            .unregister_system(id.backend())
            .map(|removed| crate::RemovedSystem::new(removed.initialized(), removed.system()))
            .map_err(crate::RegisteredSystemError::new)
    }

    /// Remove a cached zero-sized system type and return its initialized
    /// executable with its local state intact. The same system type can be
    /// cached again after this succeeds.
    pub fn unregister_system_cached<I, O, M, S>(
        &mut self,
        system: S,
    ) -> Result<crate::RemovedSystem<I, O>, crate::RegisteredSystemError<I, O>>
    where
        I: crate::SystemInput + crate::__private::SystemInput + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: 'static,
        S: crate::IntoSystem<I, O, M> + 'static,
    {
        self.inner
            .unregister_system_cached(system)
            .map(|removed| crate::RemovedSystem::new(removed.initialized(), removed.system()))
            .map_err(crate::RegisteredSystemError::new)
    }

    pub fn contains_entity(&self, entity: Entity) -> bool {
        self.inner.get_entity(entity.backend()).is_ok()
    }
    /// Fetch mutable access to an entity, panicking if the identity is stale.
    pub fn entity_mut(&mut self, entity: Entity) -> EntityMut<'_> {
        EntityMut {
            inner: self.inner.entity_mut(entity.backend()),
        }
    }
    /// Fetch mutable access without panicking when the identity is stale.
    pub fn get_entity_mut(&mut self, entity: Entity) -> Result<EntityMut<'_>, EntityNotSpawned> {
        self.inner
            .get_entity_mut(entity.backend())
            .map(|inner| EntityMut { inner })
            .map_err(|_| EntityNotSpawned { entity })
    }
    pub fn spawn_empty(&mut self) -> EntityMut<'_> {
        EntityMut {
            inner: self.inner.spawn_empty(),
        }
    }

    /// Allocate an identity that can be materialized later with [`WorldMut::spawn_at`].
    ///
    /// The returned identity is not yet a live entity: lookups and queries do
    /// not see it until it is spawned.
    pub fn reserve_entity(&mut self) -> Entity {
        Entity::from_backend(self.inner.entity_allocator().alloc())
    }

    /// Allocate several identities for later materialization.
    pub fn reserve_entities(&self, count: u32) -> impl Iterator<Item = Entity> + '_ {
        self.inner
            .entity_allocator()
            .alloc_many(count)
            .map(Entity::from_backend)
    }

    /// Materialize a previously allocated identity with a component bundle.
    pub fn spawn_at<B: Bundle>(
        &mut self,
        entity: Entity,
        bundle: B,
    ) -> Result<EntityMut<'_>, crate::EntitySpawnError> {
        bundle.spawn_at_into(self, entity)
    }

    /// Materialize a previously allocated identity without components.
    pub fn spawn_empty_at(
        &mut self,
        entity: Entity,
    ) -> Result<EntityMut<'_>, crate::EntitySpawnError> {
        self.inner
            .spawn_empty_at(entity.backend())
            .map(|inner| EntityMut { inner })
            .map_err(Into::into)
    }
    /// Clone the source entity's cloneable components into a newly spawned
    /// entity. Payloads opt into `Clone` with component derive metadata;
    /// marked entity references are remapped from source to the new identity.
    pub fn clone_entity(&mut self, source: Entity) -> Result<Entity, EntityNotSpawned> {
        self.clone_entity_with_linked_relationships(source, false)
    }

    /// Clone an entity and recursively clone entities connected through
    /// relationships marked as linked-spawn. Component clone policy and
    /// explicitly marked entity-reference remapping are preserved.
    pub fn clone_linked_entity(&mut self, source: Entity) -> Result<Entity, EntityNotSpawned> {
        self.clone_entity_with_linked_relationships(source, true)
    }

    /// Clone a selected entity group into this world. All identities are
    /// allocated before component data is copied, so explicitly mapped entity
    /// references and authored relationships between selected entities point
    /// to the corresponding clones. References outside the selection remain
    /// unchanged. Reverse relationship collections are entity-mapped with the
    /// group and relationship hooks preserve their coherence as source links
    /// are copied.
    ///
    /// The returned map identifies each source and its clone. Duplicate source
    /// identities are ignored; any missing source rejects the operation before
    /// new entities are created.
    pub fn clone_entities(
        &mut self,
        sources: impl IntoIterator<Item = Entity>,
    ) -> Result<crate::EntityMap, EntityNotSpawned> {
        let mut selected = Vec::new();
        let mut unique = HashSet::new();
        for source in sources {
            if unique.insert(source) {
                if !self.contains_entity(source) {
                    return Err(EntityNotSpawned::new(source));
                }
                selected.push(source);
            }
        }

        let mut map = crate::EntityMap::new();
        for source in &selected {
            let target = self.spawn_empty().id();
            map.insert(*source, target);
        }
        if selected.is_empty() {
            return Ok(map);
        }

        let mut cloner = bevy_ecs::entity::EntityCloner::build_opt_out(self.inner).finish();
        for source in &selected {
            cloner.clone_entity_mapped(self.inner, source.backend(), &mut map);
        }
        self.inner.flush();
        Ok(map)
    }

    fn clone_entity_with_linked_relationships(
        &mut self,
        source: Entity,
        linked_relationships: bool,
    ) -> Result<Entity, EntityNotSpawned> {
        if !self.contains_entity(source) {
            return Err(EntityNotSpawned::new(source));
        }
        let target = self.spawn_empty().id();
        let mut cloner = bevy_ecs::entity::EntityCloner::build_opt_out(self.inner);
        cloner.linked_cloning(linked_relationships);
        cloner.clone_entity(source.backend(), target.backend());
        self.inner.flush();
        Ok(target)
    }
    pub fn get<T: ComponentType, S: Storage>(&self, entity: Entity) -> Option<&T> {
        self.inner
            .get::<Component<T, S>>(entity.backend())
            .map(|value| &value.0)
    }
    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> EntityMut<'_> {
        let entity = bundle.spawn_into(self);
        self.entity_mut(entity)
    }
    /// Spawn authored bundles and return their entity identities in spawn
    /// order. Each bundle is passed through the same USF spawn contract.
    pub fn spawn_batch<'a, I, B>(&'a mut self, bundles: I) -> impl Iterator<Item = Entity> + 'a
    where
        I: IntoIterator<Item = B>,
        I::IntoIter: 'a,
        B: Bundle + 'a,
    {
        B::spawn_many_into(bundles, self).into_iter()
    }
    pub fn insert<B: Bundle>(&mut self, entity: Entity, bundle: B) -> bool {
        bundle.insert_into(self, entity)
    }
    pub fn remove<T: ComponentType, S: Storage>(&mut self, entity: Entity) -> Option<T> {
        self.inner
            .get_entity_mut(entity.backend())
            .ok()?
            .take::<Component<T, S>>()
            .map(Component::into_inner)
    }
    pub fn get_mut<T: ComponentType, S: Storage>(
        &mut self,
        entity: Entity,
    ) -> Option<ComponentMut<'_, T, S>> {
        self.inner
            .get_mut::<Component<T, S>>(entity.backend())
            .map(ComponentMut::new)
    }
    pub fn despawn(&mut self, entity: Entity) -> bool {
        self.inner.despawn(entity.backend())
    }
    /// Despawn every entity matching a USF query filter.
    ///
    /// `()` matches every entity in the underlying world. In an app-owned
    /// world, the backend may also store its own internal entities there, so
    /// use an authored-component filter when despawning content entities
    /// (`With<MyComponent>`, for example).
    pub fn despawn_all<F: crate::QueryFilter>(&mut self) {
        self.inner.despawn_all::<F::Backend>();
    }
    /// Despawn entities whose authored query data satisfies `condition`.
    /// Prefer an authored filter such as `With<MyComponent>` in app-owned
    /// worlds so internal backend entities are outside the matching domain.
    pub fn despawn_all_where<D, F>(&mut self, condition: impl FnMut(D::Item<'_>) -> bool)
    where
        D: crate::QueryData<TableStorage>,
        F: crate::QueryFilter,
    {
        self.despawn_all_where_with_storage::<D, TableStorage, F>(condition);
    }
    /// Storage-explicit form of [`despawn_all_where`](Self::despawn_all_where).
    pub fn despawn_all_where_with_storage<D, S, F>(
        &mut self,
        mut condition: impl FnMut(D::Item<'_>) -> bool,
    ) where
        S: Storage,
        D: crate::QueryData<S>,
        F: crate::QueryFilter,
    {
        self.inner
            .despawn_all_where::<<D::Backend as bevy_ecs::query::QueryData>::ReadOnly, F::Backend>(
                |item| condition(D::map_read(item)),
            );
    }
    pub fn trigger<T: Send + Sync + 'static>(&mut self, value: T) {
        self.inner.trigger(Event::new(value));
    }
    pub fn trigger_for<T: Send + Sync + 'static>(&mut self, target: Entity, value: T) {
        self.inner.trigger(EntityEvent::new(target, value));
    }
    /// Trigger an entity-targeted event while matching observers that watch
    /// any of the component types in `B`. `B` is an event tag, not inserted
    /// data; the target entity is supplied independently.
    pub fn trigger_for_components<T, B>(&mut self, target: Entity, value: T)
    where
        T: Send + Sync + 'static,
        B: crate::Bundle + 'static,
    {
        let components: Vec<_> = self
            .inner
            .register_bundle::<B::Backend>()
            .iter_explicit_components()
            .collect();
        self.inner.trigger_with(
            crate::EntityComponentEvent::new(target, value),
            bevy_ecs::event::EntityComponentsTrigger {
                components: &components,
                old_archetype: None,
                new_archetype: None,
            },
        );
    }
    pub fn write_message<T: Send + Sync + 'static>(&mut self, value: T) -> bool {
        self.inner
            .write_message(crate::Message::new(value))
            .is_some()
    }
    /// Clear every retained message of a registered message type.
    /// Returns `false` when the message queue has not been registered.
    pub fn clear_messages<T: Send + Sync + 'static>(&mut self) -> bool {
        let Some(mut messages) = self
            .inner
            .get_resource_mut::<bevy_ecs::message::Messages<crate::Message<T>>>()
        else {
            return false;
        };
        messages.clear();
        true
    }
    pub fn insert_resource<T: Send + Sync + 'static>(&mut self, resource: T) {
        self.inner.insert_resource(Resource::new(resource));
    }
    /// Insert a default resource only when no value of this type is present.
    pub fn init_resource<T: Default + Send + Sync + 'static>(&mut self) {
        self.init_resource_with(|_| T::default());
    }
    /// Create a resource from the current world only when it is absent, then
    /// return mutable access to the existing or newly created value.
    pub fn init_resource_with<T: Send + Sync + 'static>(
        &mut self,
        initialize: impl FnOnce(&mut WorldMut<'_>) -> T,
    ) -> WorldResourceMut<'_, T> {
        if !self.contains_resource::<T>() {
            let value = initialize(self);
            self.insert_resource(value);
        }
        self.get_resource_mut::<T>()
            .expect("resource was inserted or already present")
    }
    pub fn get_resource<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.inner
            .get_resource::<Resource<T>>()
            .map(|value| &value.0)
    }
    pub fn remove_resource<T: Send + Sync + 'static>(&mut self) -> Option<T> {
        self.inner
            .remove_resource::<Resource<T>>()
            .map(Resource::into_inner)
    }
    pub fn contains_resource<T: Send + Sync + 'static>(&self) -> bool {
        self.inner.contains_resource::<Resource<T>>()
    }
    /// Temporarily lend one resource alongside mutable world access. Returns
    /// `None` when the resource is absent; the resource is restored when the
    /// closure returns, including during unwinding.
    pub fn resource_scope<T: Send + Sync + 'static, R>(
        &mut self,
        f: impl FnOnce(&mut WorldMut<'_>, WorldResourceMut<'_, T>) -> R,
    ) -> Option<R> {
        self.inner.try_resource_scope(|world, resource| {
            let mut view = world.usf_view_mut();
            f(&mut view, WorldResourceMut::new(resource))
        })
    }
    pub fn get_resource_mut<T: Send + Sync + 'static>(
        &mut self,
    ) -> Option<WorldResourceMut<'_, T>> {
        self.inner
            .get_resource_mut::<Resource<T>>()
            .map(WorldResourceMut::new)
    }
    /// Fetch shared resource access, panicking if the resource is absent.
    pub fn resource<T: Send + Sync + 'static>(&self) -> &T {
        &self.inner.resource::<Resource<T>>().0
    }
    /// Fetch shared resource access with change-detection state, panicking if absent.
    pub fn resource_ref<T: Send + Sync + 'static>(&self) -> WorldResourceRef<'_, T> {
        WorldResourceRef::new(self.inner.resource_ref::<Resource<T>>())
    }
    /// Fetch mutable resource access, panicking if the resource is absent.
    pub fn resource_mut<T: Send + Sync + 'static>(&mut self) -> WorldResourceMut<'_, T> {
        WorldResourceMut::new(self.inner.resource_mut::<Resource<T>>())
    }
    pub fn insert_local_resource<T: 'static>(&mut self, value: T) {
        self.inner.insert_non_send(value);
    }
    /// Insert a default local resource only when no value of this type is present.
    pub fn init_local_resource<T: Default + 'static>(&mut self) {
        self.init_local_resource_with(|_| T::default());
    }
    /// Create a local resource from the current world only when it is absent.
    pub fn init_local_resource_with<T: 'static>(
        &mut self,
        initialize: impl FnOnce(&mut WorldMut<'_>) -> T,
    ) {
        if !self.contains_local_resource::<T>() {
            let value = initialize(self);
            self.inner.insert_non_send(value);
        }
    }
    pub fn get_local_resource<T: 'static>(&self) -> Option<&T> {
        self.inner.get_non_send::<T>()
    }
    pub fn get_local_resource_mut<T: 'static>(&mut self) -> Option<WorldLocalResourceMut<'_, T>> {
        self.inner
            .get_non_send_mut::<T>()
            .map(WorldLocalResourceMut::new)
    }
    pub fn remove_local_resource<T: 'static>(&mut self) -> Option<T> {
        self.inner.remove_non_send::<T>()
    }
    pub fn contains_local_resource<T: 'static>(&self) -> bool {
        self.inner.get_non_send::<T>().is_some()
    }
    /// Reset component change and removal tracking. Callers must do this only
    /// after every observer of the current tracking window has run.
    pub fn clear_trackers(&mut self) {
        self.inner.clear_trackers();
    }
    pub fn clear_entities(&mut self) {
        self.inner.clear_entities();
    }
    pub fn clear_resources(&mut self) {
        self.inner.clear_resources();
    }
    pub fn clear_all(&mut self) {
        self.inner.clear_all();
    }
}

/// A checked read view of one entity.
pub struct EntityRef<'w> {
    inner: bevy_ecs::world::EntityRef<'w>,
}
impl EntityRef<'_> {
    pub fn id(&self) -> Entity {
        Entity::from_backend(self.inner.id())
    }
    pub fn contains<T: ComponentType, S: Storage>(&self) -> bool {
        self.inner.contains::<Component<T, S>>()
    }
    pub fn get<T: ComponentType, S: Storage>(&self) -> Option<&T> {
        self.inner.get::<Component<T, S>>().map(Component::as_inner)
    }
    /// Fetch a shared payload reference together with its change-detection state.
    pub fn get_ref<T: ComponentType, S: Storage>(&self) -> Option<ComponentRef<'_, T>> {
        self.inner
            .get_ref::<Component<T, S>>()
            .map(|component| ComponentRef::new(component.map(Component::as_inner)))
    }

    /// Fetch several components from this entity as one authored query-data
    /// item. The result is tied to this read borrow and reports either an
    /// unregistered component type or a live entity that does not match the
    /// requested data shape.
    pub fn get_components<D>(&self) -> Result<D::Item<'_>, crate::QueryEntityError>
    where
        D: crate::__private::EntityQueryDataBackend<TableStorage>,
    {
        self.get_components_with_storage::<D, TableStorage>()
    }

    /// Storage-explicit form of [`get_components`](Self::get_components).
    pub fn get_components_with_storage<D, S>(&self) -> Result<D::Item<'_>, crate::QueryEntityError>
    where
        S: Storage,
        D: crate::__private::EntityQueryDataBackend<S>,
    {
        <D as crate::__private::EntityQueryDataBackend<S>>::get_components(&self.inner)
            .map_err(|error| crate::QueryEntityError::from_component_access(self.id(), error))
    }
}

/// A checked mutable view of one entity.
pub struct EntityMut<'w> {
    pub(crate) inner: bevy_ecs::world::EntityWorldMut<'w>,
}
impl<'w> EntityMut<'w> {
    pub fn id(&self) -> Entity {
        Entity::from_backend(self.inner.id())
    }
    pub fn contains<T: ComponentType, S: Storage>(&self) -> bool {
        self.inner.contains::<Component<T, S>>()
    }
    pub fn get<T: ComponentType, S: Storage>(&self) -> Option<&T> {
        self.inner.get::<Component<T, S>>().map(Component::as_inner)
    }
    /// Fetch a shared payload reference together with its change-detection state.
    pub fn get_ref<T: ComponentType, S: Storage>(&self) -> Option<ComponentRef<'_, T>> {
        self.inner
            .get_ref::<Component<T, S>>()
            .map(|component| ComponentRef::new(component.map(Component::as_inner)))
    }
    /// Fetch several components from this entity as one read-only authored
    /// query-data item.
    pub fn get_components<D>(&self) -> Result<D::Item<'_>, crate::QueryEntityError>
    where
        D: crate::__private::EntityQueryDataBackend<TableStorage>,
    {
        <D as crate::__private::EntityQueryDataBackend<TableStorage>>::get_components_from_mutable_entity(
            &self.inner,
        )
        .map_err(|error| crate::QueryEntityError::from_component_access(self.id(), error))
    }
    /// Storage-explicit form of [`get_components`](Self::get_components).
    pub fn get_components_with_storage<D, S>(&self) -> Result<D::Item<'_>, crate::QueryEntityError>
    where
        S: Storage,
        D: crate::__private::EntityQueryDataBackend<S>,
    {
        <D as crate::__private::EntityQueryDataBackend<S>>::get_components_from_mutable_entity(
            &self.inner,
        )
        .map_err(|error| crate::QueryEntityError::from_component_access(self.id(), error))
    }
    pub fn get_mut<T: ComponentType, S: Storage>(&mut self) -> Option<ComponentMut<'_, T, S>> {
        self.inner
            .get_mut::<Component<T, S>>()
            .map(ComponentMut::new)
    }

    /// Fetch several components from this entity as one authored mutable
    /// query-data item. Bevy checks the requested shape for mutable aliases
    /// before returning access. The result is tied to this mutable borrow.
    pub fn get_components_mut<D>(&mut self) -> Result<D::MutItem<'_>, crate::QueryEntityError>
    where
        D: crate::__private::MutableEntityQueryDataBackend<TableStorage>,
    {
        self.get_components_mut_with_storage::<D, TableStorage>()
    }

    /// Storage-explicit form of [`get_components_mut`](Self::get_components_mut).
    pub fn get_components_mut_with_storage<D, S>(
        &mut self,
    ) -> Result<D::MutItem<'_>, crate::QueryEntityError>
    where
        S: Storage,
        D: crate::__private::MutableEntityQueryDataBackend<S>,
    {
        let entity = self.id();
        <D as crate::__private::MutableEntityQueryDataBackend<S>>::get_components_mut(
            &mut self.inner,
        )
        .map_err(|error| crate::QueryEntityError::from_component_access(entity, error))
    }
    /// Insert a component or bundle into this entity.
    pub fn insert<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        self.inner.insert(bundle.into_backend());
        self
    }
    /// Insert a payload only if that storage-specific component is absent.
    pub fn insert_if_new<T: ComponentType, S: Storage>(&mut self, value: T) -> &mut Self {
        self.inner
            .insert_if_new(Component::<T, S>::with_storage(value));
        self
    }
    /// Insert a component carrier with an explicit storage strategy.
    pub fn insert_component<T: ComponentType, S: Storage>(
        &mut self,
        value: Component<T, S>,
    ) -> &mut Self {
        self.inner.insert(value);
        self
    }
    /// Remove every component represented by a component or bundle.
    pub fn remove<B: Bundle>(&mut self) -> &mut Self {
        self.inner.remove::<B::Backend>();
        self
    }
    /// Remove a component or bundle and the components required by it.
    pub fn remove_with_requires<B: Bundle>(&mut self) -> &mut Self {
        self.inner.remove_with_requires::<B::Backend>();
        self
    }
    /// Take one component payload out of this entity.
    pub fn take<T: ComponentType, S: Storage>(&mut self) -> Option<T> {
        self.inner
            .take::<Component<T, S>>()
            .map(Component::into_inner)
    }
    /// Remove every component from this entity while keeping the entity alive.
    pub fn clear(&mut self) -> &mut Self {
        self.inner.clear();
        self
    }
    pub fn despawn(self) {
        self.inner.despawn();
    }

    /// Run a closure with temporary mutable access while retaining this handle.
    pub fn reborrow_scope<R>(&mut self, f: impl FnOnce(EntityMut<'_>) -> R) -> R {
        self.inner.reborrow_scope(|inner| f(EntityMut { inner }))
    }

    /// Borrow the entity read-only without consuming this mutable handle.
    pub fn as_readonly(&self) -> EntityRef<'_> {
        EntityRef {
            inner: self.inner.as_readonly(),
        }
    }

    /// Convert this mutable handle into a read-only handle.
    pub fn into_readonly(self) -> EntityRef<'w> {
        EntityRef {
            inner: self.inner.into_readonly(),
        }
    }

    /// Attach a callback for an event targeted at this entity.
    pub fn observe<T, F>(&mut self, mut observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.inner.observe(
            move |mut event: bevy_ecs::observer::On<EntityEvent<T>>,
                  commands: bevy_ecs::system::Commands| {
                observer(
                    event.event_mut().as_inner_mut(),
                    Commands { inner: commands },
                );
            },
        );
        self
    }
}

/// A checked world lookup was given an entity identity that is not alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityNotSpawned {
    entity: Entity,
}

impl EntityNotSpawned {
    pub(crate) fn new(entity: Entity) -> Self {
        Self { entity }
    }

    pub fn entity(self) -> Entity {
        self.entity
    }
}

impl core::fmt::Display for EntityNotSpawned {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "entity {:?} is not spawned", self.entity)
    }
}

impl std::error::Error for EntityNotSpawned {}

/// Internal bridge used by `usf-app` to produce world views without making
/// backend world types part of a public method signature.
#[doc(hidden)]
pub trait BackendWorldExt {
    fn usf_view(&self) -> WorldRef<'_>;
    fn usf_view_mut(&mut self) -> WorldMut<'_>;
}
impl BackendWorldExt for bevy_ecs::world::World {
    fn usf_view(&self) -> WorldRef<'_> {
        WorldRef::new(self)
    }
    fn usf_view_mut(&mut self) -> WorldMut<'_> {
        WorldMut::new(self)
    }
}
