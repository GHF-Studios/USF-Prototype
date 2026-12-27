use crate::{
    Component, ComponentMut, ComponentRef, ComponentType, Entity, Storage, TableStorage,
    UniqueEntities,
};
use core::cmp::Ordering;
use core::marker::PhantomData;

/// Controls how USF parallel query visits divide matching entities into work
/// batches. The values describe scheduling granularity only; they do not
/// change query matching or result ordering.
#[derive(Clone, Debug)]
pub struct BatchingStrategy {
    batch_size_limits: core::ops::Range<usize>,
    batches_per_thread: usize,
}

impl Default for BatchingStrategy {
    fn default() -> Self {
        Self::new()
    }
}

impl BatchingStrategy {
    /// Create an unconstrained strategy and let the task pool choose a batch
    /// size from the largest matching storage group.
    pub const fn new() -> Self {
        Self {
            batch_size_limits: 1..usize::MAX,
            batches_per_thread: 1,
        }
    }

    /// Process exactly this many entities per batch, except for the final
    /// partial batch.
    pub const fn fixed(batch_size: usize) -> Self {
        Self {
            batch_size_limits: batch_size..batch_size,
            batches_per_thread: 1,
        }
    }

    /// Set the minimum batch size used by automatic batching.
    pub const fn min_batch_size(mut self, batch_size: usize) -> Self {
        self.batch_size_limits.start = batch_size;
        self
    }

    /// Set the maximum batch size used by automatic batching.
    pub const fn max_batch_size(mut self, batch_size: usize) -> Self {
        self.batch_size_limits.end = batch_size;
        self
    }

    /// Set how many batches each worker should receive. More batches can
    /// improve load balance for uneven work at the cost of scheduling overhead.
    pub fn batches_per_thread(mut self, count: usize) -> Self {
        assert!(count > 0, "batches per thread must be non-zero");
        self.batches_per_thread = count;
        self
    }

    fn backend(self) -> bevy_ecs::batching::BatchingStrategy {
        bevy_ecs::batching::BatchingStrategy {
            batch_size_limits: self.batch_size_limits,
            batches_per_thread: self.batches_per_thread,
        }
    }
}

/// A chainable parallel visit over read-only query items.
pub struct QueryParIter<'w, 's, D, S: Storage, F: QueryFilter>
where
    D: QueryData<S>,
{
    inner: bevy_ecs::query::QueryParIter<
        'w,
        's,
        <<D as QueryDataBackend<S>>::Backend as bevy_ecs::query::QueryData>::ReadOnly,
        F::Backend,
    >,
    marker: PhantomData<(D, S)>,
}

impl<'w, 's, D: QueryData<S>, S: Storage, F: QueryFilter> QueryParIter<'w, 's, D, S, F> {
    pub(crate) fn from_backend(
        inner: bevy_ecs::query::QueryParIter<
            'w,
            's,
            <<D as QueryDataBackend<S>>::Backend as bevy_ecs::query::QueryData>::ReadOnly,
            F::Backend,
        >,
    ) -> Self {
        Self {
            inner,
            marker: PhantomData,
        }
    }

    /// Configure work distribution for this visit.
    pub fn batching_strategy(mut self, strategy: BatchingStrategy) -> Self {
        self.inner = self.inner.batching_strategy(strategy.backend());
        self
    }

    /// Visit every matching item in parallel. Order and worker assignment are
    /// unspecified. Without the multithreaded feature this remains sequential.
    pub fn for_each(self, func: impl Fn(D::Item<'w>) + Send + Sync + Clone) {
        self.inner.for_each(|item| func(D::map_read(item)));
    }

    /// Visit items in parallel while giving each work task its own initialized
    /// accumulator. Initialization can happen more than once per worker; this
    /// is not an ordered parallel fold.
    pub fn for_each_init<T>(
        self,
        init: impl Fn() -> T + Send + Sync + Clone,
        func: impl Fn(&mut T, D::Item<'w>) + Send + Sync + Clone,
    ) {
        self.inner
            .for_each_init(init, |local, item| func(local, D::map_read(item)));
    }
}

/// A chainable parallel visit over mutable query items.
pub struct QueryParIterMut<'w, 's, D, S: Storage, F: QueryFilter>
where
    D: MutableQueryData<S>,
{
    inner: bevy_ecs::query::QueryParIter<'w, 's, D::Backend, F::Backend>,
    marker: PhantomData<(D, S)>,
}

impl<'w, 's, D: MutableQueryData<S>, S: Storage, F: QueryFilter> QueryParIterMut<'w, 's, D, S, F> {
    pub(crate) fn from_backend(
        inner: bevy_ecs::query::QueryParIter<'w, 's, D::Backend, F::Backend>,
    ) -> Self {
        Self {
            inner,
            marker: PhantomData,
        }
    }

    /// Configure work distribution for this visit.
    pub fn batching_strategy(mut self, strategy: BatchingStrategy) -> Self {
        self.inner = self.inner.batching_strategy(strategy.backend());
        self
    }

    /// Visit every matching item in parallel. Order and worker assignment are
    /// unspecified. Without the multithreaded feature this remains sequential.
    pub fn for_each(self, func: impl Fn(D::MutItem<'w>) + Send + Sync + Clone) {
        self.inner.for_each(|item| func(D::map_mut(item)));
    }

    /// Visit items in parallel while giving each work task its own initialized
    /// accumulator. Initialization can happen more than once per worker; this
    /// is not an ordered parallel fold.
    pub fn for_each_init<T>(
        self,
        init: impl Fn() -> T + Send + Sync + Clone,
        func: impl Fn(&mut T, D::MutItem<'w>) + Send + Sync + Clone,
    ) {
        self.inner
            .for_each_init(init, |local, item| func(local, D::map_mut(item)));
    }
}

/// A parallel read-only visit over a supplied entity list. Missing entities
/// and query mismatches are delivered as per-item errors.
pub struct QueryParManyIter<'w, 's, D, S: Storage, F: QueryFilter>
where
    D: QueryData<S>,
{
    inner: bevy_ecs::query::QueryParManyIter<
        'w,
        's,
        <<D as QueryDataBackend<S>>::Backend as bevy_ecs::query::QueryData>::ReadOnly,
        F::Backend,
        bevy_ecs::entity::Entity,
    >,
    marker: PhantomData<(D, S)>,
}

impl<'w, 's, D: QueryData<S>, S: Storage, F: QueryFilter> QueryParManyIter<'w, 's, D, S, F> {
    pub fn batching_strategy(mut self, strategy: BatchingStrategy) -> Self {
        self.inner = self.inner.batching_strategy(strategy.backend());
        self
    }

    pub fn for_each(
        self,
        func: impl Fn(Result<D::Item<'w>, QueryEntityError>) + Send + Sync + Clone,
    ) {
        self.inner.for_each(|item| {
            func(
                item.map(D::map_read)
                    .map_err(QueryEntityError::from_backend),
            )
        });
    }

    pub fn for_each_init<T>(
        self,
        init: impl Fn() -> T + Send + Sync + Clone,
        func: impl Fn(&mut T, Result<D::Item<'w>, QueryEntityError>) + Send + Sync + Clone,
    ) {
        self.inner.for_each_init(init, |local, item| {
            func(
                local,
                item.map(D::map_read)
                    .map_err(QueryEntityError::from_backend),
            )
        });
    }
}

/// A parallel read-only visit over a deduplicated entity collection.
pub struct QueryParManyUniqueIter<'w, 's, 'e, D, S: Storage, F: QueryFilter>
where
    D: QueryData<S>,
{
    inner: bevy_ecs::query::QueryParManyUniqueIter<
        'w,
        's,
        <<D as QueryDataBackend<S>>::Backend as bevy_ecs::query::QueryData>::ReadOnly,
        F::Backend,
        &'e bevy_ecs::entity::Entity,
    >,
    marker: PhantomData<(D, S)>,
}

impl<'w, 's, 'e, D: QueryData<S>, S: Storage, F: QueryFilter>
    QueryParManyUniqueIter<'w, 's, 'e, D, S, F>
{
    pub fn batching_strategy(mut self, strategy: BatchingStrategy) -> Self {
        self.inner = self.inner.batching_strategy(strategy.backend());
        self
    }

    pub fn for_each(
        self,
        func: impl Fn(Result<D::Item<'w>, QueryEntityError>) + Send + Sync + Clone,
    ) {
        self.inner.for_each(|item| {
            func(
                item.map(D::map_read)
                    .map_err(QueryEntityError::from_backend),
            )
        });
    }

    pub fn for_each_init<T>(
        self,
        init: impl Fn() -> T + Send + Sync + Clone,
        func: impl Fn(&mut T, Result<D::Item<'w>, QueryEntityError>) + Send + Sync + Clone,
    ) {
        self.inner.for_each_init(init, |local, item| {
            func(
                local,
                item.map(D::map_read)
                    .map_err(QueryEntityError::from_backend),
            )
        });
    }
}

/// A parallel mutable visit over a deduplicated entity collection.
pub struct QueryParManyUniqueIterMut<'w, 's, 'e, D, S: Storage, F: QueryFilter>
where
    D: MutableQueryData<S>,
{
    inner: bevy_ecs::query::QueryParManyUniqueIter<
        'w,
        's,
        D::Backend,
        F::Backend,
        &'e bevy_ecs::entity::Entity,
    >,
    marker: PhantomData<(D, S)>,
}

impl<'w, 's, 'e, D: MutableQueryData<S>, S: Storage, F: QueryFilter>
    QueryParManyUniqueIterMut<'w, 's, 'e, D, S, F>
{
    pub fn batching_strategy(mut self, strategy: BatchingStrategy) -> Self {
        self.inner = self.inner.batching_strategy(strategy.backend());
        self
    }

    pub fn for_each(
        self,
        func: impl Fn(Result<D::MutItem<'w>, QueryEntityError>) + Send + Sync + Clone,
    ) {
        self.inner
            .for_each(|item| func(item.map(D::map_mut).map_err(QueryEntityError::from_backend)));
    }

    pub fn for_each_init<T>(
        self,
        init: impl Fn() -> T + Send + Sync + Clone,
        func: impl Fn(&mut T, Result<D::MutItem<'w>, QueryEntityError>) + Send + Sync + Clone,
    ) {
        self.inner.for_each_init(init, |local, item| {
            func(
                local,
                item.map(D::map_mut).map_err(QueryEntityError::from_backend),
            )
        });
    }
}

/// A safe query predicate. Content names these USF filters; the backend filter
/// type is an implementation detail.
pub trait QueryFilter: Send + Sync + 'static {
    #[doc(hidden)]
    type Backend: bevy_ecs::query::QueryFilter;
}
impl QueryFilter for () {
    type Backend = ();
}

pub struct With<T, S: Storage = TableStorage>(PhantomData<(T, S)>);
pub struct Without<T, S: Storage = TableStorage>(PhantomData<(T, S)>);
pub struct Added<T, S: Storage = TableStorage>(PhantomData<(T, S)>);
pub struct Changed<T, S: Storage = TableStorage>(PhantomData<(T, S)>);
pub struct Or<F>(PhantomData<F>);
/// Query-data shape that matches entities with any listed component and
/// returns an `Option` for each value.
pub struct AnyOf<D>(PhantomData<D>);
/// Presence of a component on the current match without borrowing its data.
pub struct Has<T>(PhantomData<T>);

/// A requested entity could not produce a value for this query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryEntityError {
    /// The entity ID is not currently alive in the queried world.
    NotSpawned(Entity),
    /// At least one component in a direct entity-data access was never
    /// registered in the world.
    ComponentNotRegistered,
    /// The entity is alive but does not satisfy the query data or filter.
    QueryDoesNotMatch(Entity),
    /// A mutable multi-fetch requested the same entity more than once.
    AliasedMutability(Entity),
}

impl QueryEntityError {
    pub(crate) fn from_backend(error: bevy_ecs::query::QueryEntityError) -> Self {
        match error {
            bevy_ecs::query::QueryEntityError::NotSpawned(error) => {
                Self::NotSpawned(Entity::from_backend(error.entity()))
            }
            bevy_ecs::query::QueryEntityError::QueryDoesNotMatch(entity, _) => {
                Self::QueryDoesNotMatch(Entity::from_backend(entity))
            }
            bevy_ecs::query::QueryEntityError::AliasedMutability(entity) => {
                Self::AliasedMutability(Entity::from_backend(entity))
            }
        }
    }

    pub(crate) fn from_component_access(
        entity: Entity,
        error: bevy_ecs::query::QueryAccessError,
    ) -> Self {
        match error {
            bevy_ecs::query::QueryAccessError::ComponentNotRegistered => {
                Self::ComponentNotRegistered
            }
            bevy_ecs::query::QueryAccessError::EntityDoesNotMatch => {
                Self::QueryDoesNotMatch(entity)
            }
        }
    }
}

impl core::fmt::Display for QueryEntityError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotSpawned(entity) => write!(f, "entity {entity:?} is not spawned"),
            Self::ComponentNotRegistered => {
                f.write_str("a component in the requested entity data is not registered")
            }
            Self::QueryDoesNotMatch(entity) => {
                write!(f, "entity {entity:?} does not match the query")
            }
            Self::AliasedMutability(entity) => {
                write!(f, "entity {entity:?} was requested mutably more than once")
            }
        }
    }
}

impl std::error::Error for QueryEntityError {}

pub(crate) struct BackendEntityIter<'a>(pub(crate) std::iter::Copied<std::slice::Iter<'a, Entity>>);

impl Iterator for BackendEntityIter<'_> {
    type Item = bevy_ecs::entity::Entity;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(Entity::backend)
    }
}

/// Mutable many-entity query cursor. Each fetched item borrows the cursor, so
/// it must be released before the next fetch; this preserves mutable alias
/// safety even when the requested entity slice contains duplicates.
pub struct QueryManyMut<'w, 's, 'e, D, S: Storage = TableStorage, F: QueryFilter = ()>
where
    D: MutableQueryData<S>,
{
    pub(crate) inner:
        bevy_ecs::query::QueryManyIter<'w, 's, D::Backend, F::Backend, BackendEntityIter<'e>>,
    pub(crate) marker: PhantomData<(D, S, F)>,
}

impl<'w, 's, 'e, D: MutableQueryData<S>, S: Storage, F: QueryFilter>
    QueryManyMut<'w, 's, 'e, D, S, F>
{
    /// Fetch the next requested entity. Errors remain in input order and
    /// include missing entities or entities that do not match the query.
    pub fn fetch_next(&mut self) -> Option<Result<D::MutItem<'_>, QueryEntityError>> {
        self.inner.fetch_next().map(|result| {
            result
                .map(D::map_mut)
                .map_err(QueryEntityError::from_backend)
        })
    }
}

impl<T: ComponentType, S: Storage> QueryFilter for With<T, S> {
    type Backend = bevy_ecs::query::With<Component<T, S>>;
}
impl<T: ComponentType, S: Storage> QueryFilter for Without<T, S> {
    type Backend = bevy_ecs::query::Without<Component<T, S>>;
}
impl<T: ComponentType, S: Storage> QueryFilter for Added<T, S> {
    type Backend = bevy_ecs::query::Added<Component<T, S>>;
}
impl<T: ComponentType, S: Storage> QueryFilter for Changed<T, S> {
    type Backend = bevy_ecs::query::Changed<Component<T, S>>;
}
impl<A: QueryFilter, B: QueryFilter> QueryFilter for Or<(A, B)> {
    type Backend = bevy_ecs::query::Or<(A::Backend, B::Backend)>;
}
macro_rules! or_filter {
    ($($filter:ident),+) => { impl<$($filter: QueryFilter),+> QueryFilter for Or<($($filter,)+)> {
        type Backend = bevy_ecs::query::Or<($($filter::Backend,)+)>;
    } };
}
or_filter!(A, B, C);
or_filter!(A, B, C, D);
or_filter!(A, B, C, D, E);
or_filter!(A, B, C, D, E, F);
or_filter!(A, B, C, D, E, F, G);
or_filter!(A, B, C, D, E, F, G, H);
macro_rules! and_filter {
    ($($filter:ident),+) => { impl<$($filter: QueryFilter),+> QueryFilter for ($($filter,)+) { type Backend = ($($filter::Backend,)+); } };
}
and_filter!(A, B);
and_filter!(A, B, C);
and_filter!(A, B, C, D);
and_filter!(A, B, C, D, E);
and_filter!(A, B, C, D, E, F);
and_filter!(A, B, C, D, E, F, G);
and_filter!(A, B, C, D, E, F, G, H);

/// Implementation bridge for authored query shapes. The trait must be
/// reachable by generated code, but ordinary content should implement a
/// [`QueryData`] derive or use the built-in query shapes instead.
#[doc(hidden)]
pub trait QueryDataBackend<S: Storage>: Send + Sync + 'static {
    #[doc(hidden)]
    type Backend: bevy_ecs::query::QueryData + bevy_ecs::query::IterQueryData;
    type Item<'w>;
    #[doc(hidden)]
    fn map_read<'w, 's>(
        item: <<Self::Backend as bevy_ecs::query::QueryData>::ReadOnly as bevy_ecs::query::QueryData>::Item<'w, 's>,
    ) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's;
}

/// Entity-local query access bridge. The bounds live behind this trait so
/// authored APIs can stay in USF query-data terms instead of naming Bevy's
/// fetch traits.
#[doc(hidden)]
pub trait EntityQueryDataBackend<S: Storage>: QueryDataBackend<S> {
    fn get_components<'a>(
        entity: &bevy_ecs::world::EntityRef<'a>,
    ) -> Result<Self::Item<'a>, bevy_ecs::query::QueryAccessError>
    where
        Self: Sized;

    fn get_components_from_mutable_entity<'a, 'world>(
        entity: &'a bevy_ecs::world::EntityWorldMut<'world>,
    ) -> Result<Self::Item<'a>, bevy_ecs::query::QueryAccessError>
    where
        Self: Sized;
}

impl<S, D> EntityQueryDataBackend<S> for D
where
    S: Storage,
    D: QueryDataBackend<S>,
    <D::Backend as bevy_ecs::query::QueryData>::ReadOnly:
        bevy_ecs::query::ReleaseStateQueryData + bevy_ecs::query::SingleEntityQueryData,
{
    fn get_components<'a>(
        entity: &bevy_ecs::world::EntityRef<'a>,
    ) -> Result<Self::Item<'a>, bevy_ecs::query::QueryAccessError> {
        entity
            .get_components::<<Self::Backend as bevy_ecs::query::QueryData>::ReadOnly>()
            .map(Self::map_read)
    }

    fn get_components_from_mutable_entity<'a, 'world>(
        entity: &'a bevy_ecs::world::EntityWorldMut<'world>,
    ) -> Result<Self::Item<'a>, bevy_ecs::query::QueryAccessError> {
        entity
            .get_components::<<Self::Backend as bevy_ecs::query::QueryData>::ReadOnly>()
            .map(Self::map_read)
    }
}

/// A query-data shape accepted by USF queries.
pub trait QueryData<S: Storage>: QueryDataBackend<S> {}
impl<S: Storage, D: QueryDataBackend<S>> QueryData<S> for D {}

/// Backend mapping for the mutable form of a query-data shape. A shape may
/// implement this even when its values are read-only (`&T`, `Entity`, or
/// `Has<T>`); it does not grant mutable access to the underlying data.
#[doc(hidden)]
pub trait MutableQueryDataBackend<S: Storage>: QueryDataBackend<S> {
    type MutItem<'w>;
    #[doc(hidden)]
    fn map_mut<'w, 's>(
        item: <Self::Backend as bevy_ecs::query::QueryData>::Item<'w, 's>,
    ) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's;
}

/// Mutable entity-local access bridge, kept separate from ordinary query
/// iteration so only mutable query-data shapes can request the operation.
#[doc(hidden)]
pub trait MutableEntityQueryDataBackend<S: Storage>: MutableQueryDataBackend<S> {
    fn get_components_mut<'a, 'world>(
        entity: &'a mut bevy_ecs::world::EntityWorldMut<'world>,
    ) -> Result<Self::MutItem<'a>, bevy_ecs::query::QueryAccessError>
    where
        Self: Sized;
}

impl<S, D> MutableEntityQueryDataBackend<S> for D
where
    S: Storage,
    D: MutableQueryDataBackend<S>,
    D::Backend: bevy_ecs::query::ReleaseStateQueryData + bevy_ecs::query::SingleEntityQueryData,
{
    fn get_components_mut<'a, 'world>(
        entity: &'a mut bevy_ecs::world::EntityWorldMut<'world>,
    ) -> Result<Self::MutItem<'a>, bevy_ecs::query::QueryAccessError> {
        entity
            .get_components_mut::<Self::Backend>()
            .map(Self::map_mut)
    }
}

/// A query-data shape accepted by operations that support mutable fetching.
pub trait MutableQueryData<S: Storage>: QueryData<S> + MutableQueryDataBackend<S> {}
impl<S: Storage, D> MutableQueryData<S> for D where D: QueryData<S> + MutableQueryDataBackend<S> {}

impl<S: Storage> QueryDataBackend<S> for () {
    type Backend = ();
    type Item<'w> = ();

    fn map_read<'w, 's>((): ()) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
    }
}

impl<S: Storage> MutableQueryDataBackend<S> for () {
    type MutItem<'w> = ();

    fn map_mut<'w, 's>((): ()) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
    }
}

impl<T: ComponentType, S: Storage> QueryDataBackend<S> for ComponentRef<'static, T> {
    type Backend = bevy_ecs::change_detection::Ref<'static, Component<T, S>>;
    type Item<'w> = ComponentRef<'w, T>;

    fn map_read<'w, 's>(
        item: bevy_ecs::change_detection::Ref<'w, Component<T, S>>,
    ) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
        ComponentRef::new(item.map(Component::as_inner))
    }
}

impl<T: ComponentType, S: Storage> MutableQueryDataBackend<S> for ComponentRef<'static, T> {
    type MutItem<'w> = ComponentRef<'w, T>;

    fn map_mut<'w, 's>(
        item: bevy_ecs::change_detection::Ref<'w, Component<T, S>>,
    ) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
        ComponentRef::new(item.map(Component::as_inner))
    }
}

impl<T: ComponentType, S: Storage> QueryDataBackend<S> for &'static T {
    type Backend = &'static Component<T, S>;
    type Item<'w> = &'w T;
    fn map_read<'w, 's>(item: &'w Component<T, S>) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
        item.as_inner()
    }
}

impl<T: ComponentType, S: Storage> MutableQueryDataBackend<S> for &'static T {
    type MutItem<'w> = &'w T;
    fn map_mut<'w, 's>(item: &'w Component<T, S>) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
        item.as_inner()
    }
}

impl<T: ComponentType, S: Storage> QueryDataBackend<S> for &'static mut T {
    type Backend = &'static mut Component<T, S>;
    type Item<'w> = &'w T;
    fn map_read<'w, 's>(item: &'w Component<T, S>) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
        item.as_inner()
    }
}

impl<T: ComponentType, S: Storage> MutableQueryDataBackend<S> for &'static mut T {
    type MutItem<'w> = ComponentMut<'w, T, S>;
    fn map_mut<'w, 's>(
        item: bevy_ecs::change_detection::Mut<'w, Component<T, S>>,
    ) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
        ComponentMut::new(item)
    }
}

impl<S: Storage> QueryDataBackend<S> for Entity {
    type Backend = bevy_ecs::entity::Entity;
    type Item<'w> = Entity;
    fn map_read<'w, 's>(item: bevy_ecs::entity::Entity) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
        Entity::from_backend(item)
    }
}

impl<S: Storage> MutableQueryDataBackend<S> for Entity {
    type MutItem<'w> = Entity;
    fn map_mut<'w, 's>(item: bevy_ecs::entity::Entity) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
        Entity::from_backend(item)
    }
}

impl<T: ComponentType, S: Storage> QueryDataBackend<S> for Option<&'static T> {
    type Backend = Option<&'static Component<T, S>>;
    type Item<'w> = Option<&'w T>;
    fn map_read<'w, 's>(item: Option<&'w Component<T, S>>) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
        item.map(Component::as_inner)
    }
}

impl<T: ComponentType, S: Storage> MutableQueryDataBackend<S> for Option<&'static T> {
    type MutItem<'w> = Option<&'w T>;
    fn map_mut<'w, 's>(item: Option<&'w Component<T, S>>) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
        item.map(Component::as_inner)
    }
}

impl<T: ComponentType, S: Storage> QueryDataBackend<S> for Option<&'static mut T> {
    type Backend = Option<&'static mut Component<T, S>>;
    type Item<'w> = Option<&'w T>;
    fn map_read<'w, 's>(item: Option<&'w Component<T, S>>) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
        item.map(Component::as_inner)
    }
}

impl<T: ComponentType, S: Storage> MutableQueryDataBackend<S> for Option<&'static mut T> {
    type MutItem<'w> = Option<ComponentMut<'w, T, S>>;
    fn map_mut<'w, 's>(
        item: Option<bevy_ecs::change_detection::Mut<'w, Component<T, S>>>,
    ) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
        item.map(ComponentMut::new)
    }
}

impl<T: ComponentType, S: Storage> QueryDataBackend<S> for Has<T> {
    type Backend = bevy_ecs::query::Has<Component<T, S>>;
    type Item<'w> = bool;
    fn map_read<'w, 's>(item: bool) -> Self::Item<'w>
    where
        Self::Backend: 'w + 's,
    {
        item
    }
}

impl<T: ComponentType, S: Storage> MutableQueryDataBackend<S> for Has<T> {
    type MutItem<'w> = bool;
    fn map_mut<'w, 's>(item: bool) -> Self::MutItem<'w>
    where
        Self::Backend: 'w + 's,
    {
        item
    }
}

macro_rules! query_data_tuple {
    ($($type:ident : $item:ident),+) => {
        impl<S: Storage, $($type: QueryData<S>),+> QueryDataBackend<S> for ($($type,)+) {
            type Backend = ($($type::Backend,)+);
            type Item<'w> = ($($type::Item<'w>,)+);
            fn map_read<'w, 's>(item: <<Self::Backend as bevy_ecs::query::QueryData>::ReadOnly as bevy_ecs::query::QueryData>::Item<'w, 's>) -> Self::Item<'w>
            where Self::Backend: 'w + 's {
                let ($($item,)+) = item;
                ($($type::map_read($item),)+)
            }
        }
        impl<S: Storage, $($type: MutableQueryData<S>),+> MutableQueryDataBackend<S> for ($($type,)+) {
            type MutItem<'w> = ($($type::MutItem<'w>,)+);
            fn map_mut<'w, 's>(item: <Self::Backend as bevy_ecs::query::QueryData>::Item<'w, 's>) -> Self::MutItem<'w>
            where Self::Backend: 'w + 's {
                let ($($item,)+) = item;
                ($($type::map_mut($item),)+)
            }
        }
    };
}

query_data_tuple!(A: a, B: b);
query_data_tuple!(A: a, B: b, C: c);
query_data_tuple!(A: a, B: b, C: c, D: d);
query_data_tuple!(A: a, B: b, C: c, D: d, E: e);
query_data_tuple!(A: a, B: b, C: c, D: d, E: e, F: f);
query_data_tuple!(A: a, B: b, C: c, D: d, E: e, F: f, G: g);
query_data_tuple!(A: a, B: b, C: c, D: d, E: e, F: f, G: g, H: h);

macro_rules! any_of_query_data {
    ($($type:ident : $item:ident),+) => {
        impl<S: Storage, $($type: QueryData<S>),+> QueryDataBackend<S> for AnyOf<($($type,)+)> {
            type Backend = bevy_ecs::query::AnyOf<($($type::Backend,)+)>;
            type Item<'w> = ($(Option<$type::Item<'w>>,)+);
            fn map_read<'w, 's>(item: <<Self::Backend as bevy_ecs::query::QueryData>::ReadOnly as bevy_ecs::query::QueryData>::Item<'w, 's>) -> Self::Item<'w>
            where Self::Backend: 'w + 's {
                let ($($item,)+) = item;
                ($($item.map($type::map_read),)+)
            }
        }
        impl<S: Storage, $($type: MutableQueryData<S>),+> MutableQueryDataBackend<S> for AnyOf<($($type,)+)> {
            type MutItem<'w> = ($(Option<$type::MutItem<'w>>,)+);
            fn map_mut<'w, 's>(item: <Self::Backend as bevy_ecs::query::QueryData>::Item<'w, 's>) -> Self::MutItem<'w>
            where Self::Backend: 'w + 's {
                let ($($item,)+) = item;
                ($($item.map($type::map_mut),)+)
            }
        }
    };
}
any_of_query_data!(A: a);
any_of_query_data!(A: a, B: b);
any_of_query_data!(A: a, B: b, C: c);
any_of_query_data!(A: a, B: b, C: c, D: d);
any_of_query_data!(A: a, B: b, C: c, D: d, E: e);
any_of_query_data!(A: a, B: b, C: c, D: d, E: e, F: f);
any_of_query_data!(A: a, B: b, C: c, D: d, E: e, F: f, G: g);
any_of_query_data!(A: a, B: b, C: c, D: d, E: e, F: f, G: g, H: h);

/// Query access using Bevy-shaped data parameters such as `&Position` and
/// `&mut Velocity`. Storage and carrier translation remain internal.
#[derive(usf_ecs::SystemParam)]
#[system_param(builder)]
pub struct Query<'w, 's, D, F = (), S = TableStorage>
where
    D: QueryData<S>,
    F: QueryFilter,
    S: Storage,
{
    inner: bevy_ecs::system::Query<
        'w,
        's,
        <D as QueryDataBackend<S>>::Backend,
        <F as QueryFilter>::Backend,
    >,
}

impl<'w, 's, D: QueryData<S>, F: QueryFilter, S: Storage> Query<'w, 's, D, F, S> {
    /// Create a system-parameter builder for this query from a builder of its
    /// internal query field. Prefer [`QueryParamBuilder`](crate::QueryParamBuilder)
    /// for content-authored filter configuration.
    pub fn with_builder<B>(builder: B) -> impl crate::__private::SystemParamBuilder<Self>
    where
        B: crate::__private::SystemParamBuilder<
                bevy_ecs::system::Query<'w, 's, D::Backend, F::Backend>,
            >,
    {
        QueryBuilder { inner: builder }
    }

    /// Create a restricted query view that may use only access already
    /// declared by this query. The resulting lens can be passed to helpers
    /// without giving them the caller's full query authority.
    pub fn transmute_lens<NewD>(&mut self) -> QueryLens<'_, NewD, S, ()>
    where
        NewD: QueryData<S>,
        NewD::Backend: bevy_ecs::query::SingleEntityQueryData,
    {
        self.transmute_lens_filtered::<NewD, ()>()
    }

    /// Create a restricted query view while retaining or narrowing the
    /// query's filters. Both its data access and filter access must fit inside
    /// the access already declared by this query.
    pub fn transmute_lens_filtered<NewD, NewF>(&mut self) -> QueryLens<'_, NewD, S, NewF>
    where
        NewD: QueryData<S>,
        NewD::Backend: bevy_ecs::query::SingleEntityQueryData,
        NewF: QueryFilter,
    {
        QueryLens {
            inner: self
                .inner
                .transmute_lens_filtered::<NewD::Backend, NewF::Backend>(),
            marker: PhantomData,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = D::Item<'_>> + '_ {
        self.inner.iter().map(D::map_read)
    }

    /// Visit query results sorted by the authored USF query item. This first
    /// collects the read-only items, then sorts them; equal values may change
    /// order. Use this when the convenience is worth a temporary vector.
    pub fn iter_sorted_by(
        &self,
        mut compare: impl FnMut(&D::Item<'_>, &D::Item<'_>) -> Ordering,
    ) -> impl Iterator<Item = D::Item<'_>> + '_ {
        let mut items: Vec<_> = self.iter().collect();
        items.sort_unstable_by(|left, right| compare(left, right));
        items.into_iter()
    }

    /// Visit query results sorted by a key computed from each authored
    /// read-only query item. The key must implement [`Ord`]. The operation
    /// collects the results into a temporary vector before sorting.
    pub fn iter_sorted_by_key<K: Ord>(
        &self,
        mut key: impl FnMut(&D::Item<'_>) -> K,
    ) -> impl Iterator<Item = D::Item<'_>> + '_ {
        let mut items: Vec<_> = self.iter().collect();
        items.sort_by_key(|item| key(item));
        items.into_iter()
    }
    /// Iterate over every unique combination of `K` matching entities.
    /// Combinations are not returned in a stable order. `K` must be greater
    /// than zero; zero-sized combinations are rejected by the ECS backend.
    pub fn iter_combinations<const K: usize>(&self) -> impl Iterator<Item = [D::Item<'_>; K]> + '_ {
        self.inner
            .iter_combinations::<K>()
            .map(|items| items.map(D::map_read))
    }
    /// Begin a configurable parallel visit over read-only query results.
    pub fn par_iter(&self) -> QueryParIter<'_, 's, D, S, F> {
        QueryParIter {
            inner: self.inner.par_iter(),
            marker: PhantomData,
        }
    }

    /// Begin a parallel read-only visit over these requested entities.
    /// Duplicate identities are allowed because the query is read-only.
    pub fn par_iter_many(&self, entities: &[Entity]) -> QueryParManyIter<'_, 's, D, S, F> {
        QueryParManyIter {
            inner: self
                .inner
                .par_iter_many(entities.iter().copied().map(Entity::backend)),
            marker: PhantomData,
        }
    }

    /// Begin a parallel read-only visit over each entity in the unique set at
    /// most once.
    pub fn par_iter_many_unique<'e>(
        &self,
        entities: &'e UniqueEntities,
    ) -> QueryParManyUniqueIter<'_, 's, 'e, D, S, F> {
        QueryParManyUniqueIter {
            inner: self.inner.par_iter_many_unique(entities.backend()),
            marker: PhantomData,
        }
    }

    /// Visit read-only query results in parallel using the default batching
    /// strategy. Work distribution and iteration order are unspecified.
    pub fn par_for_each(&self, func: impl Fn(D::Item<'_>) + Send + Sync + Clone) {
        self.par_iter().for_each(func);
    }
    /// Fetch one entity, distinguishing an absent entity from a query mismatch.
    /// This returns `Result` so callers can inspect that distinction.
    pub fn get(&self, entity: Entity) -> Result<D::Item<'_>, QueryEntityError> {
        self.inner
            .get(entity.backend())
            .map(D::map_read)
            .map_err(QueryEntityError::from_backend)
    }
    pub fn contains(&self, entity: Entity) -> bool {
        self.inner.contains(entity.backend())
    }
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
    pub fn len(&self) -> usize {
        self.inner.iter().count()
    }
    pub fn single(&self) -> Result<D::Item<'_>, QueryCardinalityError> {
        self.inner
            .single()
            .map(D::map_read)
            .map_err(|error| match error {
                bevy_ecs::query::QuerySingleError::NoEntities(_) => QueryCardinalityError::Empty,
                bevy_ecs::query::QuerySingleError::MultipleEntities(_) => {
                    QueryCardinalityError::Multiple
                }
            })
    }
    /// Visit requested entities in the supplied order. A non-existing entity
    /// or one that does not match the query is yielded as an error instead of
    /// silently disappearing from the result.
    pub fn iter_many<'a>(
        &'a self,
        entities: &'a [Entity],
    ) -> impl Iterator<Item = Result<D::Item<'a>, QueryEntityError>> + 'a {
        self.inner
            .iter_many(entities.iter().copied().map(Entity::backend))
            .map(|result| {
                result
                    .map(D::map_read)
                    .map_err(QueryEntityError::from_backend)
            })
    }

    /// Visit each entity in a unique collection at most once. The collection
    /// iterates in entity order; stale or non-matching entities are returned
    /// as structured errors.
    pub fn iter_many_unique<'a>(
        &'a self,
        entities: &'a UniqueEntities,
    ) -> impl Iterator<Item = Result<D::Item<'a>, QueryEntityError>> + 'a {
        self.inner
            .iter_many_unique(entities.backend())
            .map(|result| {
                result
                    .map(D::map_read)
                    .map_err(QueryEntityError::from_backend)
            })
    }

    /// Fetch a fixed set of entities in input order. Missing or non-matching
    /// entities fail the entire operation.
    pub fn get_many<const N: usize>(
        &self,
        entities: [Entity; N],
    ) -> Result<[D::Item<'_>; N], QueryEntityError> {
        self.inner
            .get_many(entities.map(Entity::backend))
            .map(|items| items.map(D::map_read))
            .map_err(QueryEntityError::from_backend)
    }
}

/// A borrowed, restricted view of a query's declared component access.
///
/// A lens cannot add access that the original query did not declare. Mutable
/// access is reborrowed through [`query`](Self::query); read-only lenses also
/// support [`query_inner`](Self::query_inner) for a longer-lived shared view.
pub struct QueryLens<'w, D, S: Storage = TableStorage, F: QueryFilter = ()>
where
    D: QueryData<S>,
    D::Backend: bevy_ecs::query::SingleEntityQueryData,
{
    inner: bevy_ecs::system::QueryLens<'w, D::Backend, F::Backend>,
    marker: PhantomData<(D, S, F)>,
}

impl<'w, D, S: Storage, F: QueryFilter> QueryLens<'w, D, S, F>
where
    D: QueryData<S>,
    D::Backend: bevy_ecs::query::SingleEntityQueryData,
{
    /// Reborrow the lens as a query for the duration of this borrow.
    pub fn query(&mut self) -> Query<'_, '_, D, F, S> {
        Query {
            inner: self.inner.query(),
        }
    }
}

impl<'w, D, S: Storage, F: QueryFilter> QueryLens<'w, D, S, F>
where
    D: QueryData<S>,
    D::Backend: bevy_ecs::query::ReadOnlyQueryData + bevy_ecs::query::SingleEntityQueryData,
{
    /// Reborrow a read-only lens while retaining the world's original
    /// lifetime. This is safe because the query cannot mutate world data.
    pub fn query_inner(&self) -> Query<'w, '_, D, F, S> {
        Query {
            inner: self.inner.query_inner(),
        }
    }
}

impl<'w, 's, D: MutableQueryData<S>, F: QueryFilter, S: Storage> Query<'w, 's, D, F, S> {
    pub fn iter_mut(&mut self) -> impl Iterator<Item = D::MutItem<'_>> + '_ {
        self.inner.iter_mut().map(D::map_mut)
    }

    /// Begin a configurable parallel visit over mutable query results.
    pub fn par_iter_mut(&mut self) -> QueryParIterMut<'_, 's, D, S, F> {
        QueryParIterMut {
            inner: self.inner.par_iter_mut(),
            marker: PhantomData,
        }
    }

    /// Begin a parallel mutable visit over each entity in the unique set at
    /// most once. The unique set is required to rule out mutable aliasing.
    pub fn par_iter_many_unique_mut<'e>(
        &mut self,
        entities: &'e UniqueEntities,
    ) -> QueryParManyUniqueIterMut<'_, 's, 'e, D, S, F> {
        QueryParManyUniqueIterMut {
            inner: self.inner.par_iter_many_unique_mut(entities.backend()),
            marker: PhantomData,
        }
    }

    /// Visit mutable query results in parallel using the default batching
    /// strategy. Work distribution and iteration order are unspecified.
    pub fn par_for_each_mut(&mut self, func: impl Fn(D::MutItem<'_>) + Send + Sync + Clone) {
        self.par_iter_mut().for_each(func);
    }

    pub fn iter_combinations_mut<const K: usize>(
        &mut self,
    ) -> QueryCombinationsMut<'_, 's, D, S, F, K> {
        QueryCombinationsMut {
            inner: self.inner.iter_combinations_mut::<K>(),
            marker: PhantomData,
        }
    }

    pub fn get_mut(&mut self, entity: Entity) -> Result<D::MutItem<'_>, QueryEntityError> {
        self.inner
            .get_mut(entity.backend())
            .map(D::map_mut)
            .map_err(QueryEntityError::from_backend)
    }

    pub fn get_many_mut<const N: usize>(
        &mut self,
        entities: [Entity; N],
    ) -> Result<[D::MutItem<'_>; N], QueryEntityError> {
        self.inner
            .get_many_mut(entities.map(Entity::backend))
            .map(|items| items.map(D::map_mut))
            .map_err(QueryEntityError::from_backend)
    }

    pub fn iter_many_mut<'a>(
        &'a mut self,
        entities: &'a [Entity],
    ) -> QueryManyMut<'a, 's, 'a, D, S, F> {
        QueryManyMut {
            inner: self
                .inner
                .iter_many_mut(BackendEntityIter(entities.iter().copied())),
            marker: PhantomData,
        }
    }

    /// Mutably visit each entity in a unique collection at most once. The
    /// collection iterates in entity order; stale or non-matching entities
    /// remain in the iterator as structured errors.
    pub fn iter_many_unique_mut<'a>(
        &'a mut self,
        entities: &'a UniqueEntities,
    ) -> impl Iterator<Item = Result<D::MutItem<'a>, QueryEntityError>> + 'a {
        self.inner
            .iter_many_unique_mut(entities.backend())
            .map(|result| {
                result
                    .map(D::map_mut)
                    .map_err(QueryEntityError::from_backend)
            })
    }

    pub fn single_mut(&mut self) -> Result<D::MutItem<'_>, QueryCardinalityError> {
        self.inner
            .single_mut()
            .map(D::map_mut)
            .map_err(|error| match error {
                bevy_ecs::query::QuerySingleError::NoEntities(_) => QueryCardinalityError::Empty,
                bevy_ecs::query::QuerySingleError::MultipleEntities(_) => {
                    QueryCardinalityError::Multiple
                }
            })
    }
}

/// Mutable unique-combination cursor. `fetch_next` borrows the cursor so the
/// yielded mutable component references cannot outlive or alias the fetch.
pub struct QueryCombinationsMut<'q, 's, D, S: Storage, F: QueryFilter, const K: usize>
where
    D: MutableQueryData<S>,
{
    pub(crate) inner: bevy_ecs::query::QueryCombinationIter<
        'q,
        's,
        <D as QueryDataBackend<S>>::Backend,
        <F as QueryFilter>::Backend,
        K,
    >,
    pub(crate) marker: PhantomData<(D, S, F)>,
}
impl<D, S: Storage, F: QueryFilter, const K: usize> QueryCombinationsMut<'_, '_, D, S, F, K>
where
    D: MutableQueryData<S>,
{
    pub fn fetch_next(&mut self) -> Option<[D::MutItem<'_>; K]> {
        self.inner.fetch_next().map(|items| items.map(D::map_mut))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryCardinalityError {
    Empty,
    Multiple,
}
