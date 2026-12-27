use bevy_ecs::change_detection::{DetectChanges as _, DetectChangesMut as _};
use core::{
    marker::PhantomData,
    ops::{Deref, DerefMut},
};
use std::{any::TypeId, collections::HashMap};

/// A Rust payload type that can be stored as a USF component.
///
/// The ECS identity is the carrier pair `Component<T, S>`: one payload type
/// `T` stored with one strategy `S`. The same payload type may therefore be
/// registered separately in table and sparse storage, but those are distinct
/// component identities and query data must name the intended storage. The
/// payload does not implement a Bevy component trait; the private carrier
/// implements that backend contract and owns lifecycle registration.
pub trait ComponentType: Send + Sync + 'static {
    /// Opt in to runtime hook registration through `WorldMut`.
    /// Opted-in types install a USF dispatcher for each lifecycle slot.
    const RUNTIME_HOOKS: bool = false;
    const CLONE_BEHAVIOR: PayloadCloneBehavior = PayloadCloneBehavior::Default;
    const ON_ADD: Option<ComponentHook> = None;
    const ON_INSERT: Option<ComponentHook> = None;
    const ON_DISCARD: Option<ComponentHook> = None;
    const ON_REMOVE: Option<ComponentHook> = None;
    const ON_DESPAWN: Option<ComponentHook> = None;
    #[doc(hidden)]
    const RELATIONSHIP_ON_INSERT: bool = false;
    #[doc(hidden)]
    const RELATIONSHIP_ON_DISCARD: bool = false;
    #[doc(hidden)]
    const RELATIONSHIP_ON_DESPAWN: bool = false;

    #[doc(hidden)]
    fn run_relationship_hook<S: Storage>(
        _kind: ComponentLifecycleKind,
        _world: crate::DeferredWorld<'_>,
        _context: crate::ComponentHookContext,
    ) {
    }

    /// Register components automatically inserted when this component is added.
    #[doc(hidden)]
    fn register_required_components<S: Storage>(
        _builder: &mut RequiredComponentsBuilder<'_, '_, '_>,
    ) {
    }

    /// Clone this payload when `CLONE_BEHAVIOR` is `Clone`.
    #[doc(hidden)]
    fn clone_payload(_value: &Self) -> Option<Self>
    where
        Self: Sized,
    {
        None
    }

    /// Remap entity references explicitly marked by the component derive.
    #[doc(hidden)]
    fn map_entities<M: crate::EntityMapper>(&mut self, _mapper: &mut M) {}
}

/// Lifecycle point for an authored component hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComponentHookKind {
    Add,
    Insert,
    Discard,
    Remove,
    Despawn,
}

/// Authored callbacks registered for one component hook slot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ComponentHookSlot {
    /// Whether a callback was supplied in the component derive metadata.
    pub derive_authored: bool,
    /// Number of callbacks registered at runtime through `WorldMut`.
    pub runtime_registered: usize,
}

/// Inspection of USF-authored hooks for one component type.
///
/// This reports callbacks controlled by the USF dispatcher. Bevy does not
/// expose getters for all effective hook slots, including its internal hooks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ComponentHookInspection {
    pub component_registered: bool,
    pub on_add: ComponentHookSlot,
    pub on_insert: ComponentHookSlot,
    pub on_discard: ComponentHookSlot,
    pub on_remove: ComponentHookSlot,
    pub on_despawn: ComponentHookSlot,
}

impl ComponentHookInspection {
    pub fn slot(self, kind: ComponentHookKind) -> ComponentHookSlot {
        match kind {
            ComponentHookKind::Add => self.on_add,
            ComponentHookKind::Insert => self.on_insert,
            ComponentHookKind::Discard => self.on_discard,
            ComponentHookKind::Remove => self.on_remove,
            ComponentHookKind::Despawn => self.on_despawn,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentHookRegistrationError {
    RuntimeHooksNotEnabled,
}

#[derive(Default)]
pub(crate) struct ComponentHookRegistry {
    callbacks: HashMap<(TypeId, ComponentHookKind), Vec<ComponentHook>>,
}

impl ComponentHookRegistry {
    pub(crate) fn register<T: ComponentType, S: Storage>(
        &mut self,
        kind: ComponentHookKind,
        hook: ComponentHook,
    ) {
        self.callbacks
            .entry((TypeId::of::<Component<T, S>>(), kind))
            .or_default()
            .push(hook);
    }

    fn callbacks<T: ComponentType, S: Storage>(
        &self,
        kind: ComponentHookKind,
    ) -> Vec<ComponentHook> {
        self.callbacks
            .get(&(TypeId::of::<Component<T, S>>(), kind))
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn count<T: ComponentType, S: Storage>(&self, kind: ComponentHookKind) -> usize {
        self.callbacks
            .get(&(TypeId::of::<Component<T, S>>(), kind))
            .map_or(0, Vec::len)
    }
}

/// Marker component excluded by default from queries in USF app worlds.
/// Include it explicitly with [`crate::With`] or [`crate::Has`] to inspect
/// disabled entities.
#[derive(crate::Component)]
pub struct Disabled;

/// Clone policy selected by a component payload's derive metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PayloadCloneBehavior {
    /// Leave cloning to reflection or the world's configured default handler.
    #[default]
    Default,
    /// Do not clone the payload.
    Ignore,
    /// Clone through the payload's `Clone` implementation.
    Clone,
}

struct EntityMapperAdapter<'a, M>(&'a mut M);
impl<M: bevy_ecs::entity::EntityMapper> crate::EntityMapper for EntityMapperAdapter<'_, M> {
    fn get_mapped(&mut self, source: crate::Entity) -> crate::Entity {
        crate::Entity::from_backend(self.0.get_mapped(source.backend()))
    }

    fn set_mapped(&mut self, source: crate::Entity, target: crate::Entity) {
        self.0.set_mapped(source.backend(), target.backend());
    }
}

fn clone_component_payload<T: ComponentType, S: Storage>(
    source: &bevy_ecs::entity::SourceComponent,
    context: &mut bevy_ecs::entity::ComponentCloneCtx,
) {
    if let Some(component) = source.read::<Component<T, S>>() {
        if let Some(value) = T::clone_payload(component.as_inner()) {
            context.write_target_component(Component::<T, S>::with_storage(value));
        }
    }
}

/// A component lifecycle callback authored against USF world and entity types.
pub type ComponentHook = for<'w> fn(crate::DeferredWorld<'w>, crate::ComponentHookContext);

/// Lifecycle point used by generated relationship dispatch.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum ComponentLifecycleKind {
    Insert,
    Discard,
    Despawn,
}

/// Safe authoring surface for registering components required by a component
/// carrier. The builder is only available while the ECS registers that type.
#[doc(hidden)]
pub struct RequiredComponentsBuilder<'a, 'b, 'w> {
    inner: &'a mut bevy_ecs::component::RequiredComponentsRegistrator<'b, 'w>,
}

impl<'a, 'b, 'w> RequiredComponentsBuilder<'a, 'b, 'w> {
    pub(crate) fn new(
        inner: &'a mut bevy_ecs::component::RequiredComponentsRegistrator<'b, 'w>,
    ) -> Self {
        Self { inner }
    }

    /// Require a component constructed with its `Default` implementation.
    pub fn register<T: ComponentType + Default, S: Storage>(&mut self) {
        self.inner
            .register_required::<Component<T, S>>(|| Component::<T, S>::with_storage(T::default()));
    }

    /// Require a component constructed by a content-authored factory.
    pub fn register_with<T: ComponentType, S: Storage>(
        &mut self,
        constructor: impl Fn() -> T + 'static,
    ) {
        self.inner.register_required::<Component<T, S>>(move || {
            Component::<T, S>::with_storage(constructor())
        });
    }
}

/// Storage strategy selected for a USF component carrier.
pub trait Storage: private::Sealed + Send + Sync + 'static {
    #[doc(hidden)]
    const KIND: StorageKind;
}

/// Storage choices understood by the USF component carrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum StorageKind {
    Table,
    Sparse,
}

/// Table storage, optimized for iteration.
#[derive(Debug, Clone, Copy, Default)]
pub struct TableStorage;

/// Sparse storage, optimized for frequent insertion and removal.
#[derive(Debug, Clone, Copy, Default)]
pub struct SparseStorage;

impl Storage for TableStorage {
    const KIND: StorageKind = StorageKind::Table;
}

impl Storage for SparseStorage {
    const KIND: StorageKind = StorageKind::Sparse;
}

mod private {
    pub trait Sealed {}
    impl Sealed for super::TableStorage {}
    impl Sealed for super::SparseStorage {}
}

/// A typed component stored by the ECS. `T` is ordinary Rust data and does not
/// implement any backend trait; the carrier is the ECS component.
#[repr(transparent)]
pub struct Component<T, S: Storage = TableStorage>(pub(crate) T, PhantomData<S>);

impl<T, S: Storage> Component<T, S> {
    pub fn with_storage(value: T) -> Self {
        Self(value, PhantomData)
    }
    pub fn into_inner(self) -> T {
        self.0
    }
    pub fn as_inner(&self) -> &T {
        &self.0
    }
}
impl<T> Component<T, TableStorage> {
    pub fn new(value: T) -> Self {
        Self(value, PhantomData)
    }
}

impl<T: core::fmt::Debug, S: Storage> core::fmt::Debug for Component<T, S> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl<T: ComponentType, S: Storage> bevy_ecs::component::Component for Component<T, S> {
    const STORAGE_TYPE: bevy_ecs::component::StorageType = match S::KIND {
        StorageKind::Table => bevy_ecs::component::StorageType::Table,
        StorageKind::Sparse => bevy_ecs::component::StorageType::SparseSet,
    };
    type Mutability = bevy_ecs::component::Mutable;

    fn clone_behavior() -> bevy_ecs::component::ComponentCloneBehavior {
        match T::CLONE_BEHAVIOR {
            PayloadCloneBehavior::Default => bevy_ecs::component::ComponentCloneBehavior::Default,
            PayloadCloneBehavior::Ignore => bevy_ecs::component::ComponentCloneBehavior::Ignore,
            PayloadCloneBehavior::Clone => {
                bevy_ecs::component::ComponentCloneBehavior::Custom(clone_component_payload::<T, S>)
            }
        }
    }

    fn map_entities<E: bevy_ecs::entity::EntityMapper>(this: &mut Self, mapper: &mut E) {
        T::map_entities(&mut this.0, &mut EntityMapperAdapter(mapper));
    }

    fn on_add() -> Option<bevy_ecs::lifecycle::ComponentHook> {
        (<AddHook as HookKind<T>>::HOOK.is_some() || T::RUNTIME_HOOKS)
            .then_some(invoke_component_hook::<T, S, AddHook> as _)
    }
    fn on_insert() -> Option<bevy_ecs::lifecycle::ComponentHook> {
        (T::ON_INSERT.is_some() || T::RELATIONSHIP_ON_INSERT || T::RUNTIME_HOOKS)
            .then_some(invoke_component_hook::<T, S, InsertHook> as _)
    }
    fn on_discard() -> Option<bevy_ecs::lifecycle::ComponentHook> {
        (T::ON_DISCARD.is_some() || T::RELATIONSHIP_ON_DISCARD || T::RUNTIME_HOOKS)
            .then_some(invoke_component_hook::<T, S, DiscardHook> as _)
    }
    fn on_remove() -> Option<bevy_ecs::lifecycle::ComponentHook> {
        (<RemoveHook as HookKind<T>>::HOOK.is_some() || T::RUNTIME_HOOKS)
            .then_some(invoke_component_hook::<T, S, RemoveHook> as _)
    }
    fn on_despawn() -> Option<bevy_ecs::lifecycle::ComponentHook> {
        (T::ON_DESPAWN.is_some() || T::RELATIONSHIP_ON_DESPAWN || T::RUNTIME_HOOKS)
            .then_some(invoke_component_hook::<T, S, DespawnHook> as _)
    }

    fn register_required_components(
        _component_id: bevy_ecs::component::ComponentId,
        registrator: &mut bevy_ecs::component::RequiredComponentsRegistrator<'_, '_>,
    ) {
        T::register_required_components::<S>(&mut RequiredComponentsBuilder::new(registrator));
    }
}

impl<T, S> bevy_ecs::relationship::Relationship for Component<T, S>
where
    T: crate::Relationship,
    T::Target: crate::RelationshipTarget<Source = T>,
    S: Storage,
{
    type RelationshipTarget = Component<T::Target, S>;

    const ALLOW_SELF_REFERENTIAL: bool = T::ALLOW_SELF_REFERENTIAL;

    fn get(&self) -> bevy_ecs::entity::Entity {
        self.0.target().backend()
    }

    fn from(entity: bevy_ecs::entity::Entity) -> Self {
        Self::with_storage(T::from_target(crate::Entity::from_backend(entity)))
    }

    fn set_risky(&mut self, entity: bevy_ecs::entity::Entity) {
        self.0.set_target(crate::Entity::from_backend(entity));
    }
}

impl<T, S> bevy_ecs::relationship::RelationshipTarget for Component<T, S>
where
    T: crate::RelationshipTarget,
    T::Source: crate::Relationship<Target = T>,
    S: Storage,
{
    const LINKED_SPAWN: bool = T::LINKED_SPAWN;

    type Relationship = Component<T::Source, S>;
    type Collection = crate::RelationshipSources;

    fn collection(&self) -> &Self::Collection {
        self.0.sources()
    }

    fn collection_mut_risky(&mut self) -> &mut Self::Collection {
        self.0.sources_mut()
    }

    fn from_collection_risky(collection: Self::Collection) -> Self {
        Self::with_storage(T::from_sources(collection))
    }
}

struct AddHook;
struct InsertHook;
struct DiscardHook;
struct RemoveHook;
struct DespawnHook;

trait HookKind<T: ComponentType> {
    const HOOK: Option<ComponentHook>;
    const RELATIONSHIP_HOOK: bool;
    const RELATIONSHIP_KIND: ComponentLifecycleKind;
    const KIND: ComponentHookKind;
}
impl<T: ComponentType> HookKind<T> for AddHook {
    const HOOK: Option<ComponentHook> = T::ON_ADD;
    const RELATIONSHIP_HOOK: bool = false;
    const RELATIONSHIP_KIND: ComponentLifecycleKind = ComponentLifecycleKind::Insert;
    const KIND: ComponentHookKind = ComponentHookKind::Add;
}
impl<T: ComponentType> HookKind<T> for InsertHook {
    const HOOK: Option<ComponentHook> = T::ON_INSERT;
    const RELATIONSHIP_HOOK: bool = T::RELATIONSHIP_ON_INSERT;
    const RELATIONSHIP_KIND: ComponentLifecycleKind = ComponentLifecycleKind::Insert;
    const KIND: ComponentHookKind = ComponentHookKind::Insert;
}
impl<T: ComponentType> HookKind<T> for DiscardHook {
    const HOOK: Option<ComponentHook> = T::ON_DISCARD;
    const RELATIONSHIP_HOOK: bool = T::RELATIONSHIP_ON_DISCARD;
    const RELATIONSHIP_KIND: ComponentLifecycleKind = ComponentLifecycleKind::Discard;
    const KIND: ComponentHookKind = ComponentHookKind::Discard;
}
impl<T: ComponentType> HookKind<T> for RemoveHook {
    const HOOK: Option<ComponentHook> = T::ON_REMOVE;
    const RELATIONSHIP_HOOK: bool = false;
    const RELATIONSHIP_KIND: ComponentLifecycleKind = ComponentLifecycleKind::Discard;
    const KIND: ComponentHookKind = ComponentHookKind::Remove;
}
impl<T: ComponentType> HookKind<T> for DespawnHook {
    const HOOK: Option<ComponentHook> = T::ON_DESPAWN;
    const RELATIONSHIP_HOOK: bool = T::RELATIONSHIP_ON_DESPAWN;
    const RELATIONSHIP_KIND: ComponentLifecycleKind = ComponentLifecycleKind::Despawn;
    const KIND: ComponentHookKind = ComponentHookKind::Despawn;
}

fn invoke_component_hook<T: ComponentType, S: Storage, K: HookKind<T>>(
    mut world: bevy_ecs::world::DeferredWorld<'_>,
    context: bevy_ecs::lifecycle::HookContext,
) {
    let wrapper_context = crate::ComponentHookContext::new(context);
    if K::RELATIONSHIP_HOOK {
        T::run_relationship_hook::<S>(
            K::RELATIONSHIP_KIND,
            crate::DeferredWorld::new(world.reborrow()),
            wrapper_context,
        );
    }
    if let Some(hook) = K::HOOK {
        hook(crate::DeferredWorld::new(world.reborrow()), wrapper_context);
    }
    if T::RUNTIME_HOOKS {
        let callbacks = world
            .get_resource_mut::<crate::Resource<ComponentHookRegistry>>()
            .map(|registry| registry.0.callbacks::<T, S>(K::KIND))
            .unwrap_or_default();
        for hook in callbacks {
            hook(crate::DeferredWorld::new(world.reborrow()), wrapper_context);
        }
    }
}

/// Mutable component access returned by USF queries and world views.
pub struct ComponentMut<'w, T, S: Storage = TableStorage> {
    inner: bevy_ecs::change_detection::Mut<'w, Component<T, S>>,
}
impl<'w, T, S: Storage> ComponentMut<'w, T, S> {
    pub(crate) fn new(inner: bevy_ecs::change_detection::Mut<'w, Component<T, S>>) -> Self {
        Self { inner }
    }

    /// Whether this component was added since change detection last ran.
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }

    /// Whether this component was added or mutably accessed since change detection last ran.
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }

    /// Tick of the most recent insertion or mutable access.
    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }

    /// Mark this component changed without requiring a mutable dereference.
    pub fn set_changed(&mut self) {
        self.inner.set_changed();
    }
}
impl<T, S: Storage> Deref for ComponentMut<'_, T, S> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner.0
    }
}
impl<T, S: Storage> DerefMut for ComponentMut<'_, T, S> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner.0
    }
}
