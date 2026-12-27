//! Low-level ECS authoring imports for integrations and content that needs
//! substrate mechanisms without a semantic contract.

/// General entity, component, resource, query, system, and world imports.
pub mod prelude {
    #[cfg(feature = "multi_threaded")]
    pub use crate::ParallelCommands;
    pub use crate::{
        Added, AnyOf, BatchingStrategy, Bundle, ChangeTick, Changed, CheckChangeTicks, Command,
        Commands, Component, ComponentAdded, ComponentDespawned, ComponentDiscarded, ComponentHook,
        ComponentHookContext, ComponentInserted, ComponentLifecycleKind,
        ComponentLifecycleObserverExt, ComponentLifecycleObserverSystemExt,
        ComponentLifecycleObserverWithCondition, ComponentLifecyclePattern, ComponentMut,
        ComponentRemoved, ComponentType, ComponentsAdded, ComponentsDespawned, ComponentsDiscarded,
        ComponentsInserted, ComponentsRemoved, Deferred, DeferredWorld, Disabled, Entity,
        EntityCommands, EntityComponentEvent, EntityEvent, EntityEventPattern, EntityMap,
        EntityMapper, EntityMut, EntityNotSpawned, EntityObserverSystemExt,
        EntityObserverWithCondition, EntityRef, EntitySpawnError, Event, FromInput, FromWorld, Has,
        If, In, InMut, InRef, IntoComponentLifecycleObserver, IntoEntityComponentObserverSystem,
        IntoEntityObserverSystem, IntoObserverSystem, IntoSystem, Local, LocalResourceMut,
        LocalResourceRef, LocalState, LogLevel, MapEntities, Message, MessageId, MessageReader,
        MessageWriter, Mut, MutableQueryData, NonSend, NonSendMut, ObserverId,
        ObserverRunCondition, ObserverSystemExt, ObserverWithCondition, On, OnComponentLifecycle,
        OnEntity, OnEntityComponents, Or, ParamBuilder, ParamSet, PayloadCloneBehavior, Populated,
        PopulatedMessageReader, Query, QueryBuilder, QueryCardinalityError, QueryCombinationsMut,
        QueryData, QueryEntityError, QueryFilter, QueryLens, QueryManyMut, QueryParIter,
        QueryParIterMut, QueryParManyIter, QueryParManyUniqueIter, QueryParManyUniqueIterMut,
        QueryParamBuilder, QueryState, ReadOnlySystem, ReadOnlySystemParam, ReadQueryState, Ref,
        RegisteredSystemError, Relationship, RelationshipSources, RelationshipTarget,
        RemovedComponents, RemovedSystem, Res, ResMut, Resource, ResourceMut, ResourceRef,
        ScheduleBuildSettings, ScheduleLabel, Single, SparseStorage, StaticSystemInput,
        StaticSystemParam, Storage, StorageKind, System, SystemBuffer, SystemChangeTick,
        SystemFlags, SystemHandle, SystemId, SystemIn, SystemInput, SystemName, SystemParam,
        SystemParamBuilder, SystemParamError, SystemRunError, SystemSet, SystemState,
        SystemStateFlags, TableStorage, UniqueEntities, With, Without, WorldLocalResourceMut,
        WorldMut, WorldRef, WorldResourceMut, WorldResourceRef,
    };
}
