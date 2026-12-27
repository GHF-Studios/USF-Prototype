use crate::{
    BackendWorldExt, Bundle, Component, ComponentType, Entity, EntityEvent, EntityNotSpawned,
    Event, Resource, Storage, TableStorage, WorldMut,
};

/// A deferred operation with exclusive access to a world when its command
/// queue is applied. Custom commands preserve normal deferred timing.
pub trait Command: Send + 'static {
    fn apply(self, world: &mut WorldMut<'_>);
}
impl<F> Command for F
where
    F: for<'w> FnOnce(&mut WorldMut<'w>) + Send + 'static,
{
    fn apply(self, world: &mut WorldMut<'_>) {
        self(world);
    }
}

struct BackendCommand<C>(C);
impl<C: Command> bevy_ecs::system::Command for BackendCommand<C> {
    type Out = ();
    fn apply(self, world: &mut bevy_ecs::world::World) {
        self.0.apply(&mut world.usf_view_mut());
    }
}

struct SpawnBatch<B>(Vec<B>);
impl<B: Bundle + Send + 'static> Command for SpawnBatch<B> {
    fn apply(self, world: &mut WorldMut<'_>) {
        world.spawn_batch(self.0).count();
    }
}

struct InsertBatch<B>(Vec<(Entity, B)>);
impl<B: Bundle + Send + 'static> Command for InsertBatch<B> {
    fn apply(self, world: &mut WorldMut<'_>) {
        for (entity, bundle) in self.0 {
            world.insert(entity, bundle);
        }
    }
}

struct TryInsert<B> {
    entity: Entity,
    bundle: B,
}
impl<B: Bundle + Send + 'static> Command for TryInsert<B> {
    fn apply(self, world: &mut WorldMut<'_>) {
        self.bundle.insert_into(world, self.entity);
    }
}

struct RemoveBatch<T, S: Storage>(Vec<Entity>, core::marker::PhantomData<(T, S)>);
impl<T: ComponentType, S: Storage> Command for RemoveBatch<T, S> {
    fn apply(self, world: &mut WorldMut<'_>) {
        for entity in self.0 {
            world.remove::<T, S>(entity);
        }
    }
}

struct DespawnAll<F>(core::marker::PhantomData<F>);
impl<F: crate::QueryFilter> Command for DespawnAll<F> {
    fn apply(self, world: &mut WorldMut<'_>) {
        world.despawn_all::<F>();
    }
}

struct InitResource<T>(core::marker::PhantomData<T>);
impl<T: Default + Send + Sync + 'static> Command for InitResource<T> {
    fn apply(self, world: &mut WorldMut<'_>) {
        world.init_resource::<T>();
    }
}

struct InitResourceWith<T, F>(F, core::marker::PhantomData<T>);
impl<T, F> Command for InitResourceWith<T, F>
where
    T: Send + Sync + 'static,
    F: FnOnce(&mut WorldMut<'_>) -> T + Send + 'static,
{
    fn apply(self, world: &mut WorldMut<'_>) {
        world.init_resource_with(self.0);
    }
}

struct InsertResourceIfNeq<T>(T);
impl<T: PartialEq + Send + Sync + 'static> Command for InsertResourceIfNeq<T> {
    fn apply(self, world: &mut WorldMut<'_>) {
        if world.get_resource::<T>() != Some(&self.0) {
            world.insert_resource(self.0);
        }
    }
}

/// Deferred structural changes available inside systems.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Commands<'w, 's> {
    pub(crate) inner: bevy_ecs::system::Commands<'w, 's>,
}
impl<'w, 's> Commands<'w, 's> {
    pub fn spawn_empty(&mut self) -> EntityCommands<'_, 'w, 's> {
        let entity = Entity::from_backend(self.inner.spawn_empty().id());
        self.entity(entity)
    }
    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> EntityCommands<'_, 'w, 's> {
        let entity = bundle.command_spawn(self);
        self.entity(entity)
    }
    /// Queue authored bundles for deferred spawning, in iteration order.
    pub fn spawn_batch<I, B>(&mut self, bundles: I)
    where
        I: IntoIterator<Item = B>,
        B: Bundle + Send + 'static,
    {
        self.queue(SpawnBatch(bundles.into_iter().collect()));
    }
    /// Queue the same bundle type for multiple entities. Stale entity IDs are
    /// ignored when the command queue is applied, matching `insert`.
    pub fn insert_batch<I, B>(&mut self, entities: I)
    where
        I: IntoIterator<Item = (Entity, B)>,
        B: Bundle + Send + 'static,
    {
        self.queue(InsertBatch(entities.into_iter().collect()));
    }
    /// Queue removal of one component type from multiple entities. Stale
    /// identities and entities without the component are ignored.
    pub fn remove_component_batch<T: ComponentType, S: Storage, I: IntoIterator<Item = Entity>>(
        &mut self,
        entities: I,
    ) {
        self.queue(RemoveBatch::<T, S>(
            entities.into_iter().collect(),
            core::marker::PhantomData,
        ));
    }
    /// Queue despawning entities that match a USF query filter. An empty
    /// filter matches every entity in the underlying world, including app
    /// internals; prefer an authored `With<T>` filter for content entities.
    pub fn despawn_all<F: crate::QueryFilter>(&mut self) {
        self.queue(DespawnAll::<F>(core::marker::PhantomData));
    }
    /// Queue despawning entities whose authored query data satisfies
    /// `condition`. The condition is evaluated when deferred commands apply.
    pub fn despawn_all_where<D, F>(
        &mut self,
        condition: impl FnMut(D::Item<'_>) -> bool + Send + 'static,
    ) where
        D: crate::QueryData<crate::TableStorage>,
        F: crate::QueryFilter,
    {
        self.despawn_all_where_with_storage::<D, crate::TableStorage, F>(condition);
    }
    /// Storage-explicit form of [`despawn_all_where`](Self::despawn_all_where).
    pub fn despawn_all_where_with_storage<D, S, F>(
        &mut self,
        mut condition: impl FnMut(D::Item<'_>) -> bool + Send + 'static,
    ) where
        S: Storage,
        D: crate::QueryData<S>,
        F: crate::QueryFilter,
    {
        self.inner
            .despawn_all_where::<<D::Backend as bevy_ecs::query::QueryData>::ReadOnly, F::Backend>(
                move |item| condition(D::map_read(item)),
            );
    }
    pub fn insert<B: Bundle>(&mut self, entity: Entity, bundle: B) {
        bundle.command_insert(self, entity);
    }
    pub fn despawn(&mut self, entity: Entity) {
        self.inner.entity(entity.backend()).despawn();
    }
    /// Queue a global event. Observers run when the command queue is applied.
    pub fn trigger<T: Send + Sync + 'static>(&mut self, value: T) {
        self.inner.trigger(Event::new(value));
    }
    /// Queue an event targeted at one entity.
    pub fn trigger_for<T: Send + Sync + 'static>(&mut self, target: Entity, value: T) {
        self.inner.trigger(EntityEvent::new(target, value));
    }

    /// Register a system once this command queue is applied and return its typed ID.
    pub fn register_system<I, O, M>(
        &mut self,
        system: impl crate::IntoSystem<I, O, M> + 'static,
    ) -> crate::SystemId<I, O>
    where
        I: crate::SystemInput + crate::__private::SystemInput + Send + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: Send + 'static,
    {
        let id = self.inner.register_system(system);
        crate::SystemId::new(Entity::from_backend(id.entity()))
    }

    /// Queue a previously registered no-input, unit-output system for execution.
    pub fn run_system(&mut self, id: impl Into<crate::SystemId<(), ()>> + Send) {
        self.inner.run_system(id.into().backend());
    }

    /// Queue a previously registered unit-output system with its caller input.
    pub fn run_system_with<I>(
        &mut self,
        id: impl Into<crate::SystemId<I, ()>> + Send,
        input: <I as crate::SystemInput>::Inner<'static>,
    ) where
        I: crate::SystemInput + crate::__private::SystemInput + Send + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        <I as crate::SystemInput>::Inner<'static>: Send,
    {
        self.inner.run_system_with(id.into().backend(), input);
    }

    /// Queue a cached zero-sized, no-input system for execution. The system is
    /// registered on first use and retained by the world; backend failures are
    /// reported through its normal deferred-command error path.
    pub fn run_system_cached<M, S>(&mut self, system: S)
    where
        M: 'static,
        S: crate::IntoSystem<(), (), M> + Send + 'static,
    {
        self.inner.run_system_cached(system);
    }

    /// Queue a cached zero-sized system with caller input for execution.
    /// Backend failures are reported through its normal deferred-command
    /// error path.
    pub fn run_system_cached_with<I, M, S>(
        &mut self,
        system: S,
        input: <I as crate::SystemInput>::Inner<'static>,
    ) where
        I: crate::SystemInput + crate::__private::SystemInput + Send + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        <I as crate::SystemInput>::Inner<'static>: Send,
        M: 'static,
        S: crate::IntoSystem<I, (), M> + Send + 'static,
    {
        self.inner.run_system_cached_with(system, input);
    }

    /// Queue removal of a cached zero-sized system. A missing cached system
    /// follows the backend's deferred-command error path.
    pub fn unregister_system_cached<I, O, M, S>(&mut self, system: S)
    where
        I: crate::SystemInput + crate::__private::SystemInput + Send + 'static,
        for<'i> I: crate::__private::SystemInput<Inner<'i> = <I as crate::SystemInput>::Inner<'i>>,
        O: 'static,
        M: 'static,
        S: crate::IntoSystem<I, O, M> + Send + 'static,
    {
        self.inner.unregister_system_cached(system);
    }
    pub fn write_message<T: Send + Sync + 'static>(&mut self, value: T) {
        self.inner.write_message(crate::Message::new(value));
    }
    pub fn insert_component<T: ComponentType>(&mut self, entity: Entity, value: T) {
        self.inner
            .entity(entity.backend())
            .insert(Component::<T, TableStorage>::new(value));
    }
    pub fn remove_component<T: ComponentType, S: Storage>(&mut self, entity: Entity) {
        self.inner
            .entity(entity.backend())
            .remove::<Component<T, S>>();
    }
    pub fn insert_resource<T: Send + Sync + 'static>(&mut self, resource: T) {
        self.inner.insert_resource(Resource::new(resource));
    }
    /// Initialize a resource at command-application time if it is still absent.
    pub fn init_resource<T: Default + Send + Sync + 'static>(&mut self) {
        self.queue(InitResource::<T>(core::marker::PhantomData));
    }
    /// Initialize a resource at command-application time if it is still absent.
    /// The initializer receives USF world access at that time.
    pub fn init_resource_with<T, F>(&mut self, initialize: F)
    where
        T: Send + Sync + 'static,
        F: FnOnce(&mut WorldMut<'_>) -> T + Send + 'static,
    {
        self.queue(InitResourceWith::<T, F>(
            initialize,
            core::marker::PhantomData,
        ));
    }
    /// Queue an insertion only if the resource differs when the command is applied.
    pub fn insert_resource_if_neq<T: PartialEq + Send + Sync + 'static>(&mut self, resource: T) {
        self.queue(InsertResourceIfNeq(resource));
    }
    pub fn remove_resource<T: Send + Sync + 'static>(&mut self) {
        self.inner.remove_resource::<Resource<T>>();
    }

    pub fn queue<C: Command>(&mut self, command: C) {
        self.inner.queue(BackendCommand(command));
    }

    pub fn entity<'a>(&'a mut self, entity: Entity) -> EntityCommands<'a, 'w, 's> {
        EntityCommands {
            commands: self,
            entity,
        }
    }

    /// Fetch deferred commands for an entity that is currently alive or has
    /// already been reserved by this command queue.
    pub fn get_entity<'a>(
        &'a mut self,
        entity: Entity,
    ) -> Result<EntityCommands<'a, 'w, 's>, EntityNotSpawned> {
        self.inner
            .get_entity(entity.backend())
            .map_err(|_| EntityNotSpawned::new(entity))?;
        Ok(self.entity(entity))
    }
}

/// Deferred commands available to systems that process work in parallel.
///
/// Each [`command_scope`](Self::command_scope) receives the ordinary USF
/// command surface for the current worker. The backend merges those queues at
/// its normal deferred-application point.
#[cfg(feature = "multi_threaded")]
#[derive(bevy_ecs::system::SystemParam)]
pub struct ParallelCommands<'w, 's> {
    inner: bevy_ecs::system::ParallelCommands<'w, 's>,
}

#[cfg(feature = "multi_threaded")]
impl ParallelCommands<'_, '_> {
    /// Queue USF commands from the current parallel worker.
    pub fn command_scope<R>(&self, f: impl FnOnce(Commands<'_, '_>) -> R) -> R {
        self.inner
            .command_scope(|commands| f(commands.usf_commands()))
    }
}

/// Scoped deferred operations for one entity.
pub struct EntityCommands<'a, 'w, 's> {
    pub(crate) commands: &'a mut Commands<'w, 's>,
    pub(crate) entity: Entity,
}
impl EntityCommands<'_, '_, '_> {
    pub fn id(&self) -> Entity {
        self.entity
    }
    pub fn insert<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        bundle.command_insert(self.commands, self.entity);
        self
    }
    /// Queue a bundle insertion that silently does nothing if the entity has
    /// been despawned before this command is applied.
    pub fn try_insert<B: Bundle + Send + 'static>(&mut self, bundle: B) -> &mut Self {
        self.commands.queue(TryInsert {
            entity: self.entity,
            bundle,
        });
        self
    }
    /// Queue an insertion only when `condition` is true. The condition is
    /// evaluated now; the entity lookup and insertion remain deferred.
    pub fn try_insert_if<B: Bundle + Send + 'static>(
        &mut self,
        bundle: B,
        condition: impl FnOnce() -> bool,
    ) -> &mut Self {
        if condition() {
            self.try_insert(bundle)
        } else {
            self
        }
    }
    /// Queue a bundle insertion without replacing components already present
    /// on the entity. Missing entities are ignored when the command is applied.
    pub fn try_insert_if_new<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        bundle.command_try_insert_if_new(self.commands, self.entity);
        self
    }
    /// Queue a non-replacing insertion when `condition` is true. The
    /// condition is evaluated now; insertion remains deferred.
    pub fn try_insert_if_new_and<B: Bundle>(
        &mut self,
        bundle: B,
        condition: impl FnOnce() -> bool,
    ) -> &mut Self {
        if condition() {
            self.try_insert_if_new(bundle)
        } else {
            self
        }
    }
    /// Queue removal of every component represented by a component or bundle.
    pub fn remove<B: Bundle>(&mut self) -> &mut Self {
        self.commands
            .inner
            .entity(self.entity.backend())
            .remove::<B::Backend>();
        self
    }
    /// Queue removal of a component or bundle and the components required by
    /// it.
    pub fn remove_with_requires<B: Bundle>(&mut self) -> &mut Self {
        self.commands
            .inner
            .entity(self.entity.backend())
            .remove_with_requires::<B::Backend>();
        self
    }
    /// Queue removal of the bundle, silently ignoring an entity that is stale
    /// when the command is applied.
    pub fn try_remove<B: Bundle>(&mut self) -> &mut Self {
        self.commands
            .inner
            .entity(self.entity.backend())
            .try_remove::<B::Backend>();
        self
    }
    /// Queue removal of every component while keeping the entity alive.
    pub fn clear(&mut self) -> &mut Self {
        self.commands.inner.entity(self.entity.backend()).clear();
        self
    }
    pub fn despawn(&mut self) -> &mut Self {
        self.commands.despawn(self.entity);
        self
    }
    /// Queue a despawn that silently ignores an entity that is stale when
    /// the command is applied.
    pub fn try_despawn(&mut self) -> &mut Self {
        self.commands
            .inner
            .entity(self.entity.backend())
            .try_despawn();
        self
    }
    pub fn trigger<T: Send + Sync + 'static>(&mut self, value: T) -> &mut Self {
        self.commands.trigger_for(self.entity, value);
        self
    }

    /// Queue a callback for an event targeted at this entity.
    pub fn observe<T, F>(&mut self, mut observer: F) -> &mut Self
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.commands.inner.entity(self.entity.backend()).observe(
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

/// Internal bridge used by `usf-app` to adapt backend observer parameters.
#[doc(hidden)]
pub trait BackendCommandsExt<'w, 's> {
    fn usf_commands(self) -> Commands<'w, 's>;
}
impl<'w, 's> BackendCommandsExt<'w, 's> for bevy_ecs::system::Commands<'w, 's> {
    fn usf_commands(self) -> Commands<'w, 's> {
        Commands { inner: self }
    }
}
