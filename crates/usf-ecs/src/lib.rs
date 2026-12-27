//! USF-owned ECS authoring types backed by a private Bevy ECS implementation.
#![deny(unsafe_code)]

extern crate self as usf_ecs;

mod bundle;
mod change_detection;
mod commands;
mod component;
mod entity;
mod event;
mod message;
mod observer;
mod query;
mod query_builder;
mod query_param;
mod query_state;
mod relationship;
mod resource;
mod schedule;
pub mod semantic;
pub mod substrate;
mod system;
mod world;

pub use bundle::Bundle;
pub use change_detection::{
    ChangeTick, CheckChangeTicks, ComponentRef, Mut, Ref, RemovedComponents,
};
#[cfg(feature = "multi_threaded")]
pub use commands::ParallelCommands;
pub use commands::{BackendCommandsExt, Command, Commands, EntityCommands};
pub use component::{
    Component, ComponentHook, ComponentHookInspection, ComponentHookKind,
    ComponentHookRegistrationError, ComponentHookSlot, ComponentLifecycleKind, ComponentMut,
    ComponentType, Disabled, PayloadCloneBehavior, RequiredComponentsBuilder, SparseStorage,
    Storage, StorageKind, TableStorage,
};
pub use entity::{Entity, EntityMap, EntityMapper, EntitySpawnError, MapEntities, UniqueEntities};
pub use event::{EntityComponentEvent, EntityEvent, Event};
pub use message::{Message, MessageId, MessageReader, MessageWriter, PopulatedMessageReader};
pub use observer::{
    ComponentAdded, ComponentDespawned, ComponentDiscarded, ComponentInserted,
    ComponentLifecycleObserverExt, ComponentLifecycleObserverSystemExt,
    ComponentLifecycleObserverWithCondition, ComponentLifecyclePattern, ComponentRemoved,
    ComponentsAdded, ComponentsDespawned, ComponentsDiscarded, ComponentsInserted,
    ComponentsRemoved, EntityEventPattern, EntityObserverSystemExt, EntityObserverWithCondition,
    IntoComponentLifecycleObserver, IntoEntityComponentObserverSystem, IntoEntityObserverSystem,
    IntoObserverSystem, ObserverId, ObserverRunCondition, ObserverSystemExt, ObserverWithCondition,
    On, OnComponentLifecycle, OnEntity, OnEntityComponents,
};
pub use query::{
    Added, AnyOf, BatchingStrategy, Changed, Has, MutableQueryData, Or, Query,
    QueryCardinalityError, QueryCombinationsMut, QueryData, QueryEntityError, QueryFilter,
    QueryLens, QueryManyMut, QueryParIter, QueryParIterMut, QueryParManyIter,
    QueryParManyUniqueIter, QueryParManyUniqueIterMut, With, Without,
};
pub use query_builder::{QueryBuilder, QueryParamBuilder};
pub use query_param::{Populated, Single};
pub use query_state::{QueryState, ReadQueryState};
pub use relationship::{Relationship, RelationshipSources, RelationshipTarget};
pub use resource::{
    LocalResourceMut, LocalResourceRef, NonSend, NonSendMut, Res, ResMut, Resource, ResourceMut,
    ResourceRef, WorldLocalResourceMut, WorldResourceMut, WorldResourceRef,
};
#[doc(hidden)]
pub use schedule::{BackendScheduleLabel, BackendSystemSet};
pub use schedule::{LogLevel, ScheduleBuildSettings};
pub use schedule::{ScheduleLabel, SystemSet};
pub use system::{
    Deferred, FromInput, FromWorld, If, In, InMut, InRef, IntoSystem, Local, LocalState,
    ParamBuilder, ParamSet, ReadOnlySystem, ReadOnlySystemParam, RegisteredSystemError,
    RemovedSystem, StaticSystemInput, StaticSystemParam, System, SystemBuffer, SystemChangeTick,
    SystemFlags, SystemHandle, SystemId, SystemIn, SystemInput, SystemName, SystemParam,
    SystemParamBuilder, SystemParamError, SystemRunError, SystemState, SystemStateFlags,
};
pub use usf_ecs_macros::SystemParam;
pub use usf_ecs_macros::{
    Bundle, Component, FromInput, FromWorld, MapEntities, QueryData, ScheduleLabel, SystemInput,
    SystemSet,
};
/// Implementation paths used by USF derives. Authored content should use the
/// public USF names and does not need to name these backend items.
#[doc(hidden)]
pub mod __private {
    pub use crate::observer::{
        IntoComponentLifecycleRegistration, IntoEntityComponentObserverRegistration,
        IntoEntityObserverRegistration, IntoObserverRegistration,
    };
    /// Opaque support bound for USF bundle conversions.
    pub trait BackendBundle: bevy_ecs::bundle::Bundle {}

    impl<B: bevy_ecs::bundle::Bundle> BackendBundle for B {}

    /// Access the backend world for USF app scheduling bridges.
    pub fn backend_world_mut<'a, 'w>(
        world: &'a mut crate::WorldMut<'w>,
    ) -> &'a mut bevy_ecs::world::World {
        world.inner
    }
    pub use crate::observer::IntoConditionedComponentLifecycleRegistration;
    pub use crate::query::{
        EntityQueryDataBackend, MutableEntityQueryDataBackend, MutableQueryDataBackend,
        QueryDataBackend,
    };
    pub use crate::relationship::{source_discard, source_insert, target_despawn, target_discard};
    // Narrow backend bridges required by derive expansion. Do not expose the
    // whole Bevy crate here: ordinary content should have no route to author
    // against arbitrary backend APIs through this support module.
    pub use bevy_ecs::change_detection::Tick as BackendTick;
    pub use bevy_ecs::query::QueryData as BackendQueryData;
    pub use bevy_ecs::system::{SystemMeta, SystemParamValidationError};
    pub use bevy_ecs::world::FromWorld as BackendFromWorldTrait;
    pub use bevy_ecs::world::unsafe_world_cell::UnsafeWorldCell as BackendUnsafeWorldCell;
    pub use bevy_ecs::world::{DeferredWorld as BackendDeferredWorld, World as BackendWorld};
    /// Bounds satisfied by a USF `FromWorld` payload whose derive emitted the
    /// backend bridge required by system initialization.
    pub trait BackendFromWorld:
        crate::FromWorld + bevy_ecs::world::FromWorld + Send + Sync + 'static
    {
    }
    impl<T> BackendFromWorld for T where
        T: crate::FromWorld + bevy_ecs::world::FromWorld + Send + Sync + 'static
    {
    }
    pub use bevy_ecs::system::IntoObserverSystem;
    pub use bevy_ecs::system::{
        BoxedSystem, FromInput, IntoAdapterSystem, IntoPipeSystem, IntoSystem, ParamBuilder,
        ReadOnlySystem, ReadOnlySystemParam, RegisteredSystemError, RunSystemError, System,
        SystemAccess, SystemHandle, SystemId, SystemInput, SystemParam, SystemParamBuilder,
        SystemStateFlags, WithInputFromWrapper, WithInputWrapper,
        despawn_unused_registered_systems,
    };

    /// Adapter used by USF derives to construct values from a backend world
    /// without requiring authored code to name the backend world type.
    pub fn world_mut_from_backend(world: &mut bevy_ecs::world::World) -> crate::WorldMut<'_> {
        crate::WorldMut::from_backend(world)
    }
}
#[doc(hidden)]
pub use world::BackendWorldExt;
pub use world::{
    ComponentHookContext, DeferredWorld, EntityMut, EntityNotSpawned, EntityRef, WorldMut, WorldRef,
};

/// Bevy version used internally by this implementation.
pub const SUBSTRATE_VERSION: &str = "0.20.1";

/// Semantic USF authoring imports. General ECS mechanics are available from
/// [`substrate::prelude`].
pub mod prelude {
    pub use crate::semantic::prelude::*;
}
