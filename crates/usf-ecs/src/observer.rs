use core::marker::PhantomData;

use crate::{BackendCommandsExt, Commands, Entity, Storage, TableStorage, WorldMut};

/// A component lifecycle pattern that can be observed through the USF ECS.
///
/// The backend pattern remains an implementation detail of the registration
/// bridge. Content names these USF pattern markers in observer signatures.
pub trait ComponentLifecyclePattern: Send + Sync + 'static {
    #[doc(hidden)]
    type BackendPattern: bevy_ecs::event::EventPattern;
}

/// Match when a component is first added to an entity.
pub struct ComponentAdded<T, S: Storage = TableStorage>(PhantomData<fn() -> (T, S)>);
/// Match whenever a component is inserted, including replacement.
pub struct ComponentInserted<T, S: Storage = TableStorage>(PhantomData<fn() -> (T, S)>);
/// Match when an existing component is discarded, including replacement.
pub struct ComponentDiscarded<T, S: Storage = TableStorage>(PhantomData<fn() -> (T, S)>);
/// Match when a component is removed from an entity.
pub struct ComponentRemoved<T, S: Storage = TableStorage>(PhantomData<fn() -> (T, S)>);
/// Match when an entity carrying a component is despawned.
pub struct ComponentDespawned<T, S: Storage = TableStorage>(PhantomData<fn() -> (T, S)>);

/// Match when any component in a bundle is first added to an entity.
/// The bundle is an OR pattern: any member can trigger the observer.
pub struct ComponentsAdded<B: crate::Bundle>(PhantomData<fn() -> B>);
/// Match whenever any component in a bundle is inserted, including replacement.
/// The bundle is an OR pattern: any member can trigger the observer.
pub struct ComponentsInserted<B: crate::Bundle>(PhantomData<fn() -> B>);
/// Match when any existing component in a bundle is discarded, including replacement.
/// The bundle is an OR pattern: any member can trigger the observer.
pub struct ComponentsDiscarded<B: crate::Bundle>(PhantomData<fn() -> B>);
/// Match when any component in a bundle is removed from an entity.
/// The bundle is an OR pattern: any member can trigger the observer.
pub struct ComponentsRemoved<B: crate::Bundle>(PhantomData<fn() -> B>);
/// Match when an entity carrying any component in a bundle is despawned.
/// The bundle is an OR pattern: any member can trigger the observer.
pub struct ComponentsDespawned<B: crate::Bundle>(PhantomData<fn() -> B>);

/// A safe entity-event pattern that matches the bundle's component types.
/// The bundle is used as a type filter; it is not inserted into the entity.
pub struct EntityEventPattern<T, B: crate::Bundle>(PhantomData<fn() -> (T, B)>);

impl<T: Send + Sync + 'static, B: crate::Bundle + 'static> bevy_ecs::event::EventPattern
    for EntityEventPattern<T, B>
{
    type Event = crate::EntityComponentEvent<T>;
    type Components = B::Backend;
}

macro_rules! lifecycle_pattern {
    ($marker:ident, $backend:ident) => {
        impl<T: crate::ComponentType, S: Storage> ComponentLifecyclePattern for $marker<T, S> {
            type BackendPattern = bevy_ecs::lifecycle::$backend<crate::Component<T, S>>;
        }
    };
}

lifecycle_pattern!(ComponentAdded, Add);
lifecycle_pattern!(ComponentInserted, Insert);
lifecycle_pattern!(ComponentDiscarded, Discard);
lifecycle_pattern!(ComponentRemoved, Remove);
lifecycle_pattern!(ComponentDespawned, Despawn);

macro_rules! bundle_lifecycle_pattern {
    ($marker:ident, $backend:ident) => {
        impl<B: crate::Bundle + 'static> ComponentLifecyclePattern for $marker<B> {
            type BackendPattern = bevy_ecs::lifecycle::$backend<B::Backend>;
        }
    };
}

bundle_lifecycle_pattern!(ComponentsAdded, Add);
bundle_lifecycle_pattern!(ComponentsInserted, Insert);
bundle_lifecycle_pattern!(ComponentsDiscarded, Discard);
bundle_lifecycle_pattern!(ComponentsRemoved, Remove);
bundle_lifecycle_pattern!(ComponentsDespawned, Despawn);

/// Observer input for a USF component lifecycle pattern.
pub type OnComponentLifecycle<'w, 't, P> =
    bevy_ecs::observer::On<'w, 't, <P as ComponentLifecyclePattern>::BackendPattern>;

/// Typed entity access for the built-in component lifecycle observer inputs.
pub trait ComponentLifecycleObserverExt {
    /// Entity whose component lifecycle caused this observer invocation.
    fn entity(&self) -> Entity;
}

macro_rules! lifecycle_observer_ext {
    ($backend:ident) => {
        impl<'w, 't, B: crate::__private::BackendBundle> ComponentLifecycleObserverExt
            for bevy_ecs::observer::On<'w, 't, bevy_ecs::lifecycle::$backend<B>>
        {
            fn entity(&self) -> Entity {
                Entity::from_backend(self.event().entity)
            }
        }
    };
}

lifecycle_observer_ext!(Add);
lifecycle_observer_ext!(Insert);
lifecycle_observer_ext!(Discard);
lifecycle_observer_ext!(Remove);
lifecycle_observer_ext!(Despawn);

/// USF-facing conversion for systems that observe component lifecycle patterns.
pub trait IntoComponentLifecycleObserver<P: ComponentLifecyclePattern, Marker>:
    crate::__private::IntoObserverSystem<P::BackendPattern, Marker>
{
}

impl<P, Marker, S> IntoComponentLifecycleObserver<P, Marker> for S
where
    P: ComponentLifecyclePattern,
    S: crate::__private::IntoObserverSystem<P::BackendPattern, Marker>,
{
}

/// Internal registration conversion for lifecycle observer systems.
#[doc(hidden)]
pub trait IntoComponentLifecycleRegistration<P: ComponentLifecyclePattern, Marker> {
    fn into_observer_registration(self) -> ObserverRegistration;
}

impl<P, Marker, S> IntoComponentLifecycleRegistration<P, Marker> for S
where
    P: ComponentLifecyclePattern,
    S: IntoComponentLifecycleObserver<P, Marker>
        + bevy_ecs::observer::IntoObserver<(P::BackendPattern, Marker)>,
{
    fn into_observer_registration(self) -> ObserverRegistration {
        ObserverRegistration {
            inner: bevy_ecs::observer::IntoObserver::into_observer(self),
        }
    }
}

/// A component lifecycle observer with one or more read-only run conditions.
#[must_use]
pub struct ComponentLifecycleObserverWithCondition<
    P: ComponentLifecyclePattern,
    Marker,
    S: IntoComponentLifecycleObserver<P, Marker>,
> {
    inner: bevy_ecs::observer::ObserverWithCondition<P::BackendPattern, Marker, S>,
    pattern: PhantomData<fn() -> P>,
}

impl<P, Marker, S> ComponentLifecycleObserverWithCondition<P, Marker, S>
where
    P: ComponentLifecyclePattern,
    S: IntoComponentLifecycleObserver<P, Marker>,
{
    /// Add another condition. All conditions must return `true` for the
    /// observer to run.
    pub fn run_if<C, ConditionMarker>(self, condition: C) -> Self
    where
        C: ObserverRunCondition<ConditionMarker>,
        <C as crate::__private::IntoSystem<(), bool, ConditionMarker>>::System:
            crate::__private::ReadOnlySystem,
    {
        Self {
            inner: self.inner.run_if(condition),
            pattern: PhantomData,
        }
    }
}

/// Adds read-only run conditions to a component lifecycle observer system.
pub trait ComponentLifecycleObserverSystemExt<P, Marker>:
    IntoComponentLifecycleObserver<P, Marker> + Sized
where
    P: ComponentLifecyclePattern,
{
    /// Run this observer only when the condition returns `true`.
    fn run_if_lifecycle<C, ConditionMarker>(
        self,
        condition: C,
    ) -> ComponentLifecycleObserverWithCondition<P, Marker, Self>
    where
        C: ObserverRunCondition<ConditionMarker>,
        <C as crate::__private::IntoSystem<(), bool, ConditionMarker>>::System:
            crate::__private::ReadOnlySystem,
    {
        ComponentLifecycleObserverWithCondition {
            inner: bevy_ecs::observer::ObserverSystemExt::run_if(self, condition),
            pattern: PhantomData,
        }
    }
}

impl<P, Marker, S> ComponentLifecycleObserverSystemExt<P, Marker> for S
where
    P: ComponentLifecyclePattern,
    S: IntoComponentLifecycleObserver<P, Marker>,
{
}

/// Internal registration conversion for a condition-bearing lifecycle observer.
#[doc(hidden)]
pub trait IntoConditionedComponentLifecycleRegistration<P: ComponentLifecyclePattern> {
    fn into_observer_registration(self) -> ObserverRegistration;
}

impl<P, HandlerMarker, S> IntoConditionedComponentLifecycleRegistration<P>
    for ComponentLifecycleObserverWithCondition<P, HandlerMarker, S>
where
    P: ComponentLifecyclePattern,
    S: IntoComponentLifecycleObserver<P, HandlerMarker>,
    bevy_ecs::observer::ObserverWithCondition<P::BackendPattern, HandlerMarker, S>:
        bevy_ecs::observer::IntoObserver<bevy_ecs::observer::ObserverWithConditionMarker>,
{
    fn into_observer_registration(self) -> ObserverRegistration {
        ObserverRegistration {
            inner: bevy_ecs::observer::IntoObserver::into_observer(self.inner),
        }
    }
}

/// Observer system input for a globally triggered USF [`crate::Event<T>`].
///
/// This keeps the event payload in the normal USF system parameter list, so
/// observer functions can also request queries, resources, local state, and
/// other supported parameters.
pub type On<'w, 't, T> = bevy_ecs::observer::On<'w, 't, crate::Event<T>>;

/// Observer system input for a USF [`crate::EntityEvent<T>`].
///
/// The event payload exposes its target through [`crate::EntityEvent::target`]
/// and participates in the same USF system parameter list as [`On`].
pub type OnEntity<'w, 't, T> = bevy_ecs::observer::On<'w, 't, crate::EntityEvent<T>>;

/// Observer input for an entity-targeted event filtered by a component bundle.
pub type OnEntityComponents<'w, 't, T, B> =
    bevy_ecs::observer::On<'w, 't, EntityEventPattern<T, B>>;

/// Conversion accepted by [`WorldMut::add_observer_system`].
///
/// Observer functions use [`On<T>`] as their first parameter and may request
/// any other USF system parameters after it.
pub trait IntoObserverSystem<T: Send + Sync + 'static, Marker>:
    crate::__private::IntoObserverSystem<crate::Event<T>, Marker>
{
}

impl<T: Send + Sync + 'static, Marker, S> IntoObserverSystem<T, Marker> for S where
    S: crate::__private::IntoObserverSystem<crate::Event<T>, Marker>
{
}

/// Conversion accepted by [`WorldMut::add_entity_observer_system`].
///
/// Entity-event observer functions use [`OnEntity<T>`] as their first
/// parameter and may request any other USF system parameters after it.
pub trait IntoEntityObserverSystem<T: Send + Sync + 'static, Marker>:
    crate::__private::IntoObserverSystem<crate::EntityEvent<T>, Marker>
{
}

/// A read-only Boolean system that gates an observer invocation.
///
/// Conditions use the same USF system parameters as scheduled systems. They
/// are checked for every matching trigger and may keep local system state.
pub trait ObserverRunCondition<Marker>: crate::IntoSystem<(), bool, Marker>
where
    <Self as crate::__private::IntoSystem<(), bool, Marker>>::System:
        crate::__private::ReadOnlySystem,
{
}

impl<C, Marker> ObserverRunCondition<Marker> for C
where
    C: crate::IntoSystem<(), bool, Marker>,
    <C as crate::__private::IntoSystem<(), bool, Marker>>::System: crate::__private::ReadOnlySystem,
{
}

/// A global observer system with a run condition.
#[must_use]
pub struct ObserverWithCondition<T: Send + Sync + 'static, Marker, S: IntoObserverSystem<T, Marker>>
{
    inner: bevy_ecs::observer::ObserverWithCondition<crate::Event<T>, Marker, S>,
}

impl<T, Marker, S> ObserverWithCondition<T, Marker, S>
where
    T: Send + Sync + 'static,
    S: IntoObserverSystem<T, Marker>,
{
    /// Add another condition. All conditions must return `true` for the
    /// observer to run.
    pub fn run_if<C, ConditionMarker>(self, condition: C) -> Self
    where
        C: ObserverRunCondition<ConditionMarker>,
        <C as crate::__private::IntoSystem<(), bool, ConditionMarker>>::System:
            crate::__private::ReadOnlySystem,
    {
        Self {
            inner: bevy_ecs::observer::ObserverWithCondition::run_if(self.inner, condition),
        }
    }
}

/// An entity-event observer system with a run condition.
#[must_use]
pub struct EntityObserverWithCondition<
    T: Send + Sync + 'static,
    Marker,
    S: IntoEntityObserverSystem<T, Marker>,
> {
    inner: bevy_ecs::observer::ObserverWithCondition<crate::EntityEvent<T>, Marker, S>,
}

impl<T, Marker, S> EntityObserverWithCondition<T, Marker, S>
where
    T: Send + Sync + 'static,
    S: IntoEntityObserverSystem<T, Marker>,
{
    /// Add another condition. All conditions must return `true` for the
    /// observer to run.
    pub fn run_if<C, ConditionMarker>(self, condition: C) -> Self
    where
        C: ObserverRunCondition<ConditionMarker>,
        <C as crate::__private::IntoSystem<(), bool, ConditionMarker>>::System:
            crate::__private::ReadOnlySystem,
    {
        Self {
            inner: bevy_ecs::observer::ObserverWithCondition::run_if(self.inner, condition),
        }
    }
}

/// Adds run conditions to a global-event observer system.
pub trait ObserverSystemExt<T: Send + Sync + 'static, Marker>:
    IntoObserverSystem<T, Marker> + Sized
{
    /// Run this observer only when the condition returns `true`.
    fn run_if<C, ConditionMarker>(self, condition: C) -> ObserverWithCondition<T, Marker, Self>
    where
        C: ObserverRunCondition<ConditionMarker>,
        <C as crate::__private::IntoSystem<(), bool, ConditionMarker>>::System:
            crate::__private::ReadOnlySystem,
    {
        ObserverWithCondition {
            inner: bevy_ecs::observer::ObserverSystemExt::run_if(self, condition),
        }
    }
}

impl<T, Marker, S> ObserverSystemExt<T, Marker> for S
where
    T: Send + Sync + 'static,
    S: IntoObserverSystem<T, Marker>,
{
}

/// Adds run conditions to an entity-event observer system.
pub trait EntityObserverSystemExt<T: Send + Sync + 'static, Marker>:
    IntoEntityObserverSystem<T, Marker> + Sized
{
    /// Run this observer only when the condition returns `true`.
    fn run_if<C, ConditionMarker>(
        self,
        condition: C,
    ) -> EntityObserverWithCondition<T, Marker, Self>
    where
        C: ObserverRunCondition<ConditionMarker>,
        <C as crate::__private::IntoSystem<(), bool, ConditionMarker>>::System:
            crate::__private::ReadOnlySystem,
    {
        EntityObserverWithCondition {
            inner: bevy_ecs::observer::ObserverSystemExt::run_if(self, condition),
        }
    }
}

impl<T, Marker, S> EntityObserverSystemExt<T, Marker> for S
where
    T: Send + Sync + 'static,
    S: IntoEntityObserverSystem<T, Marker>,
{
}

/// Internal registration conversion shared by raw and conditioned handlers.
#[doc(hidden)]
pub struct ObserverRegistration {
    inner: bevy_ecs::observer::Observer,
}

/// Internal conversion accepted by observer registration methods.
#[doc(hidden)]
pub trait IntoObserverRegistration<T: Send + Sync + 'static, Marker> {
    fn into_observer_registration(self) -> ObserverRegistration;
}

impl<T, Marker, S> IntoObserverRegistration<T, Marker> for S
where
    T: Send + Sync + 'static,
    S: IntoObserverSystem<T, Marker> + bevy_ecs::observer::IntoObserver<(crate::Event<T>, Marker)>,
{
    fn into_observer_registration(self) -> ObserverRegistration {
        ObserverRegistration {
            inner: bevy_ecs::observer::IntoObserver::into_observer(self),
        }
    }
}

impl<T, HandlerMarker, S> IntoObserverRegistration<T, ()>
    for ObserverWithCondition<T, HandlerMarker, S>
where
    T: Send + Sync + 'static,
    S: IntoObserverSystem<T, HandlerMarker>,
    bevy_ecs::observer::ObserverWithCondition<crate::Event<T>, HandlerMarker, S>:
        bevy_ecs::observer::IntoObserver<bevy_ecs::observer::ObserverWithConditionMarker>,
{
    fn into_observer_registration(self) -> ObserverRegistration {
        ObserverRegistration {
            inner: bevy_ecs::observer::IntoObserver::into_observer(self.inner),
        }
    }
}

pub trait IntoEntityObserverRegistration<T: Send + Sync + 'static, Marker> {
    fn into_observer_registration(self) -> ObserverRegistration;
}

impl<T, Marker, S> IntoEntityObserverRegistration<T, Marker> for S
where
    T: Send + Sync + 'static,
    S: IntoEntityObserverSystem<T, Marker>
        + bevy_ecs::observer::IntoObserver<(crate::EntityEvent<T>, Marker)>,
{
    fn into_observer_registration(self) -> ObserverRegistration {
        ObserverRegistration {
            inner: bevy_ecs::observer::IntoObserver::into_observer(self),
        }
    }
}

impl<T, HandlerMarker, S> IntoEntityObserverRegistration<T, ()>
    for EntityObserverWithCondition<T, HandlerMarker, S>
where
    T: Send + Sync + 'static,
    S: IntoEntityObserverSystem<T, HandlerMarker>,
    bevy_ecs::observer::ObserverWithCondition<crate::EntityEvent<T>, HandlerMarker, S>:
        bevy_ecs::observer::IntoObserver<bevy_ecs::observer::ObserverWithConditionMarker>,
{
    fn into_observer_registration(self) -> ObserverRegistration {
        ObserverRegistration {
            inner: bevy_ecs::observer::IntoObserver::into_observer(self.inner),
        }
    }
}

impl<T: Send + Sync + 'static, Marker, S> IntoEntityObserverSystem<T, Marker> for S where
    S: crate::__private::IntoObserverSystem<crate::EntityEvent<T>, Marker>
{
}

/// Conversion accepted by [`WorldMut::add_entity_component_observer_system`].
pub trait IntoEntityComponentObserverSystem<T, B, Marker>:
    crate::__private::IntoObserverSystem<EntityEventPattern<T, B>, Marker>
where
    T: Send + Sync + 'static,
    B: crate::Bundle + 'static,
{
}

impl<T, B, Marker, S> IntoEntityComponentObserverSystem<T, B, Marker> for S
where
    T: Send + Sync + 'static,
    B: crate::Bundle + 'static,
    S: crate::__private::IntoObserverSystem<EntityEventPattern<T, B>, Marker>,
{
}

#[doc(hidden)]
pub trait IntoEntityComponentObserverRegistration<T, B, Marker> {
    fn into_observer_registration(self) -> ObserverRegistration;
}

impl<T, B, Marker, S> IntoEntityComponentObserverRegistration<T, B, Marker> for S
where
    T: Send + Sync + 'static,
    B: crate::Bundle + 'static,
    S: IntoEntityComponentObserverSystem<T, B, Marker>
        + bevy_ecs::observer::IntoObserver<(EntityEventPattern<T, B>, Marker)>,
{
    fn into_observer_registration(self) -> ObserverRegistration {
        ObserverRegistration {
            inner: bevy_ecs::observer::IntoObserver::into_observer(self),
        }
    }
}

/// Identity of a world-registered observer. It is valid only in the world
/// that created it and becomes stale when the observer is removed or its
/// world is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObserverId {
    world: bevy_ecs::world::WorldId,
    entity: Entity,
}

impl WorldMut<'_> {
    fn register_component_lifecycle_observer<P, Marker, S>(&mut self, observer: S) -> ObserverId
    where
        P: ComponentLifecyclePattern,
        S: IntoComponentLifecycleRegistration<P, Marker>,
    {
        let entity = self
            .inner
            .spawn(observer.into_observer_registration().inner)
            .id();
        ObserverId {
            world: self.inner.id(),
            entity: Entity::from_backend(entity),
        }
    }

    /// Register a component lifecycle observer with read-only world conditions.
    /// Chain `.run_if(...)` calls on the observer before passing it here.
    pub fn add_component_lifecycle_observer_with_condition<P>(
        &mut self,
        observer: impl IntoConditionedComponentLifecycleRegistration<P>,
    ) -> ObserverId
    where
        P: ComponentLifecyclePattern,
    {
        let entity = self
            .inner
            .spawn(observer.into_observer_registration().inner)
            .id();
        ObserverId {
            world: self.inner.id(),
            entity: Entity::from_backend(entity),
        }
    }

    /// Observe the first addition of a component to an entity.
    pub fn add_component_added_observer<T, S, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        T: crate::ComponentType,
        S: Storage,
        Handler: IntoComponentLifecycleRegistration<ComponentAdded<T, S>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentAdded<T, S>, _, _>(observer)
    }

    /// Observe every insertion of a component, including replacement.
    pub fn add_component_inserted_observer<T, S, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        T: crate::ComponentType,
        S: Storage,
        Handler: IntoComponentLifecycleRegistration<ComponentInserted<T, S>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentInserted<T, S>, _, _>(observer)
    }

    /// Observe when a component is discarded, including replacement.
    pub fn add_component_discarded_observer<T, S, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        T: crate::ComponentType,
        S: Storage,
        Handler: IntoComponentLifecycleRegistration<ComponentDiscarded<T, S>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentDiscarded<T, S>, _, _>(observer)
    }

    /// Observe when a component is removed from an entity.
    pub fn add_component_removed_observer<T, S, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        T: crate::ComponentType,
        S: Storage,
        Handler: IntoComponentLifecycleRegistration<ComponentRemoved<T, S>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentRemoved<T, S>, _, _>(observer)
    }

    /// Observe when an entity carrying a component is despawned.
    pub fn add_component_despawned_observer<T, S, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        T: crate::ComponentType,
        S: Storage,
        Handler: IntoComponentLifecycleRegistration<ComponentDespawned<T, S>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentDespawned<T, S>, _, _>(observer)
    }

    /// Observe addition of any component represented by a bundle. Bundle
    /// members use OR matching: the observer runs for each matching member.
    pub fn add_components_added_observer<B, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        B: crate::Bundle + 'static,
        Handler: IntoComponentLifecycleRegistration<ComponentsAdded<B>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentsAdded<B>, _, _>(observer)
    }

    /// Observe insertion of any component represented by a bundle, including
    /// replacement. Bundle members use OR matching.
    pub fn add_components_inserted_observer<B, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        B: crate::Bundle + 'static,
        Handler: IntoComponentLifecycleRegistration<ComponentsInserted<B>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentsInserted<B>, _, _>(observer)
    }

    /// Observe discard of any existing component represented by a bundle,
    /// including replacement. Bundle members use OR matching.
    pub fn add_components_discarded_observer<B, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        B: crate::Bundle + 'static,
        Handler: IntoComponentLifecycleRegistration<ComponentsDiscarded<B>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentsDiscarded<B>, _, _>(observer)
    }

    /// Observe removal of any component represented by a bundle. Bundle
    /// members use OR matching.
    pub fn add_components_removed_observer<B, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        B: crate::Bundle + 'static,
        Handler: IntoComponentLifecycleRegistration<ComponentsRemoved<B>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentsRemoved<B>, _, _>(observer)
    }

    /// Observe despawn of an entity carrying any component represented by a
    /// bundle. Bundle members use OR matching.
    pub fn add_components_despawned_observer<B, Marker, Handler>(
        &mut self,
        observer: Handler,
    ) -> ObserverId
    where
        B: crate::Bundle + 'static,
        Handler: IntoComponentLifecycleRegistration<ComponentsDespawned<B>, Marker>,
    {
        self.register_component_lifecycle_observer::<ComponentsDespawned<B>, _, _>(observer)
    }

    /// Register a system that observes every globally triggered event payload
    /// of type `T`.
    ///
    /// The observer system takes [`On<T>`] first, followed by any supported
    /// USF system parameters. Use [`WorldMut::add_observer`] for the smaller
    /// callback form that only needs the payload and deferred commands.
    pub fn add_observer_system<T, Marker, S>(&mut self, observer: S) -> ObserverId
    where
        T: Send + Sync + 'static,
        S: IntoObserverRegistration<T, Marker>,
    {
        let entity = self
            .inner
            .spawn(observer.into_observer_registration().inner)
            .id();
        ObserverId {
            world: self.inner.id(),
            entity: Entity::from_backend(entity),
        }
    }

    /// Register a system that observes every entity-targeted event payload of
    /// type `T`.
    ///
    /// The observer system takes [`OnEntity<T>`] first, followed by any
    /// supported USF system parameters. `OnEntity<T>` exposes the event's
    /// target through its event payload.
    pub fn add_entity_observer_system<T, Marker, S>(&mut self, observer: S) -> ObserverId
    where
        T: Send + Sync + 'static,
        S: IntoEntityObserverRegistration<T, Marker>,
    {
        let entity = self
            .inner
            .spawn(observer.into_observer_registration().inner)
            .id();
        ObserverId {
            world: self.inner.id(),
            entity: Entity::from_backend(entity),
        }
    }

    /// Register an entity-targeted observer for an event tagged with one or
    /// more component types. The observer input is `OnEntityComponents<T, B>`.
    pub fn add_entity_component_observer_system<T, B, Marker, S>(
        &mut self,
        observer: S,
    ) -> ObserverId
    where
        T: Send + Sync + 'static,
        B: crate::Bundle + 'static,
        S: IntoEntityComponentObserverRegistration<T, B, Marker>,
    {
        let entity = self
            .inner
            .spawn(observer.into_observer_registration().inner)
            .id();
        ObserverId {
            world: self.inner.id(),
            entity: Entity::from_backend(entity),
        }
    }

    /// Register a callback for a globally triggered event payload.
    pub fn add_observer<T, F>(&mut self, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.add_observer_if(|_| true, observer)
    }

    /// Register a callback for a global event only when its payload matches a
    /// content-authored predicate.
    ///
    /// The predicate runs for each trigger before the callback. It is useful
    /// for event-local filtering; conditions that depend on world state belong
    /// in an authored observer system instead.
    pub fn add_observer_if<T, F, C>(&mut self, mut condition: C, mut observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(&mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(&T) -> bool + Send + Sync + 'static,
    {
        let entity = self
            .inner
            .add_observer(
                move |mut event: bevy_ecs::observer::On<crate::Event<T>>,
                      commands: bevy_ecs::system::Commands| {
                    if condition(event.event().as_inner()) {
                        observer(event.event_mut().as_inner_mut(), commands.usf_commands());
                    }
                },
            )
            .id();
        ObserverId {
            world: self.inner.id(),
            entity: Entity::from_backend(entity),
        }
    }

    /// Register a callback for an event targeted at a USF entity.
    pub fn add_entity_observer<T, F>(&mut self, observer: F) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
    {
        self.add_entity_observer_if(|_, _| true, observer)
    }

    /// Register a callback for an entity-targeted event only when its target
    /// and payload match a content-authored predicate.
    ///
    /// The predicate runs for each trigger before the callback. It is useful
    /// for event-local filtering; conditions that depend on world state belong
    /// in an authored observer system instead.
    pub fn add_entity_observer_if<T, F, C>(
        &mut self,
        mut condition: C,
        mut observer: F,
    ) -> ObserverId
    where
        T: Send + Sync + 'static,
        F: FnMut(Entity, &mut T, Commands<'_, '_>) + Send + Sync + 'static,
        C: FnMut(Entity, &T) -> bool + Send + Sync + 'static,
    {
        let entity = self
            .inner
            .add_observer(
                move |mut event: bevy_ecs::observer::On<crate::EntityEvent<T>>,
                      commands: bevy_ecs::system::Commands| {
                    let target = event.event().target();
                    if condition(target, event.event().as_inner()) {
                        observer(
                            target,
                            event.event_mut().as_inner_mut(),
                            commands.usf_commands(),
                        );
                    }
                },
            )
            .id();
        ObserverId {
            world: self.inner.id(),
            entity: Entity::from_backend(entity),
        }
    }

    /// Remove an observer previously returned by [`WorldMut::add_observer`].
    /// Returns false if the observer belongs to another world or is already gone.
    pub fn remove_observer(&mut self, observer: ObserverId) -> bool {
        observer.world == self.inner.id() && self.inner.despawn(observer.entity.backend())
    }
}
