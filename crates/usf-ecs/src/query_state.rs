use crate::{
    Entity, MutableQueryData, QueryData, QueryEntityError, QueryFilter, QueryManyMut, QueryParIter,
    QueryParIterMut, UniqueEntities, WorldMut, WorldRef,
};
use core::cmp::Ordering;
use core::marker::PhantomData;

/// A persistent read-only query shape for manual access outside a scheduled
/// system. The state should be created against the world it will query.
pub struct ReadQueryState<D, S: crate::Storage = crate::TableStorage, F: QueryFilter = ()>
where
    D: QueryData<S>,
{
    inner: bevy_ecs::query::QueryState<D::Backend, F::Backend>,
    marker: PhantomData<(D, S, F)>,
}

impl<D: QueryData<S>, S: crate::Storage, F: QueryFilter> ReadQueryState<D, S, F> {
    pub fn new(world: &mut WorldMut<'_>) -> Self {
        Self {
            inner: world.inner.query_filtered::<D::Backend, F::Backend>(),
            marker: PhantomData,
        }
    }

    /// Attempt to create query state using only an existing world registry.
    /// This returns `None` when the query's component types are not registered.
    pub fn try_new(world: &WorldRef<'_>) -> Option<Self> {
        Some(Self {
            inner: world.inner.try_query_filtered::<D::Backend, F::Backend>()?,
            marker: PhantomData,
        })
    }

    pub fn iter<'w, 's>(
        &'s mut self,
        world: &'w WorldRef<'_>,
    ) -> impl Iterator<Item = D::Item<'w>> + 's
    where
        'w: 's,
    {
        self.inner.iter(world.inner).map(D::map_read)
    }

    /// Begin a parallel visit over every matching entity. Archetype matches
    /// are refreshed before the visit; result order and worker assignment are
    /// unspecified.
    pub fn par_iter<'w, 's>(
        &'s mut self,
        world: &'w WorldRef<'_>,
    ) -> QueryParIter<'w, 's, D, S, F> {
        QueryParIter::from_backend(self.inner.par_iter(world.inner))
    }

    /// Visit read-only query results sorted by their authored USF values.
    /// This collects the results into a temporary vector before sorting, and
    /// equal values may change order.
    pub fn iter_sorted_by<'w, 's>(
        &'s mut self,
        world: &'w WorldRef<'_>,
        mut compare: impl FnMut(&D::Item<'w>, &D::Item<'w>) -> Ordering,
    ) -> impl Iterator<Item = D::Item<'w>> + 's
    where
        'w: 's,
    {
        let mut items: Vec<_> = self.iter(world).collect();
        items.sort_unstable_by(|left, right| compare(left, right));
        items.into_iter()
    }

    /// Visit read-only query results sorted by a key computed from each
    /// authored USF value. The key must implement [`Ord`]. This collects the
    /// results into a temporary vector before sorting.
    pub fn iter_sorted_by_key<'w, 's, K: Ord>(
        &'s mut self,
        world: &'w WorldRef<'_>,
        mut key: impl FnMut(&D::Item<'w>) -> K,
    ) -> impl Iterator<Item = D::Item<'w>> + 's
    where
        'w: 's,
    {
        let mut items: Vec<_> = self.iter(world).collect();
        items.sort_by_key(|item| key(item));
        items.into_iter()
    }

    /// Iterate over every unique combination of `K` matching entities.
    /// Combinations are not returned in a stable order. `K` must be greater
    /// than zero; zero-sized combinations are rejected by the ECS backend.
    pub fn iter_combinations<'w, 's, const K: usize>(
        &'s mut self,
        world: &'w WorldRef<'_>,
    ) -> impl Iterator<Item = [D::Item<'w>; K]> + 's
    where
        'w: 's,
    {
        self.inner
            .iter_combinations::<K>(world.inner)
            .map(|items| items.map(D::map_read))
    }

    /// Iterate without refreshing the cached archetypes. Call
    /// [`update_archetypes`](Self::update_archetypes) after structural world
    /// changes and before using this method. The shared borrow allows more
    /// than one read iterator to remain alive at the same time.
    pub fn iter_manual<'w, 's>(
        &'s self,
        world: &'w WorldRef<'_>,
    ) -> impl Iterator<Item = D::Item<'w>> + 's
    where
        'w: 's,
    {
        self.inner.iter_manual(world.inner).map(D::map_read)
    }

    pub fn get<'w>(
        &mut self,
        world: &'w WorldRef<'_>,
        entity: Entity,
    ) -> Result<D::Item<'w>, QueryEntityError> {
        self.inner
            .get(world.inner, entity.backend())
            .map(D::map_read)
            .map_err(QueryEntityError::from_backend)
    }

    /// Fetch one entity without refreshing the cached archetypes. Call
    /// [`update_archetypes`](Self::update_archetypes) after structural world
    /// changes and before using this method.
    pub fn get_manual<'w>(
        &self,
        world: &'w WorldRef<'_>,
        entity: Entity,
    ) -> Result<D::Item<'w>, QueryEntityError> {
        self.inner
            .get_manual(world.inner, entity.backend())
            .map(D::map_read)
            .map_err(QueryEntityError::from_backend)
    }

    pub fn get_many<'w, const N: usize>(
        &mut self,
        world: &'w WorldRef<'_>,
        entities: [Entity; N],
    ) -> Result<[D::Item<'w>; N], QueryEntityError> {
        self.inner
            .get_many(world.inner, entities.map(Entity::backend))
            .map(|items| items.map(D::map_read))
            .map_err(QueryEntityError::from_backend)
    }

    pub fn iter_many<'w, 's>(
        &'s mut self,
        world: &'w WorldRef<'_>,
        entities: &'s [Entity],
    ) -> impl Iterator<Item = Result<D::Item<'w>, QueryEntityError>> + 's
    where
        'w: 's,
    {
        self.inner
            .iter_many(world.inner, entities.iter().copied().map(Entity::backend))
            .map(|result| {
                result
                    .map(D::map_read)
                    .map_err(QueryEntityError::from_backend)
            })
    }

    /// Visit each requested entity at most once in entity order, refreshing
    /// cached archetypes before access.
    pub fn iter_many_unique<'w, 's>(
        &'s mut self,
        world: &'w WorldRef<'_>,
        entities: &'s UniqueEntities,
    ) -> impl Iterator<Item = Result<D::Item<'w>, QueryEntityError>> + 's
    where
        'w: 's,
    {
        self.inner
            .iter_many_unique(world.inner, entities.backend())
            .map(|result| {
                result
                    .map(D::map_read)
                    .map_err(QueryEntityError::from_backend)
            })
    }

    /// Visit each requested entity at most once without refreshing cached
    /// archetypes. Call [`update_archetypes`](Self::update_archetypes) after
    /// structural world changes and before using this method.
    pub fn iter_many_unique_manual<'w, 's>(
        &'s self,
        world: &'w WorldRef<'_>,
        entities: &'s UniqueEntities,
    ) -> impl Iterator<Item = Result<D::Item<'w>, QueryEntityError>> + 's
    where
        'w: 's,
    {
        self.inner
            .iter_many_unique_manual(world.inner, entities.backend())
            .map(|result| {
                result
                    .map(D::map_read)
                    .map_err(QueryEntityError::from_backend)
            })
    }

    pub fn contains(&mut self, world: &WorldRef<'_>, entity: Entity) -> bool {
        self.inner.get(world.inner, entity.backend()).is_ok()
    }

    /// Refresh the cached set of matching storage groups after the world has
    /// changed. Normal query operations perform this refresh automatically.
    pub fn update_archetypes(&mut self, world: &WorldRef<'_>) {
        self.inner.update_archetypes(world.inner);
    }

    pub fn is_empty(&mut self, world: &WorldRef<'_>) -> bool {
        self.inner.iter(world.inner).next().is_none()
    }

    pub fn len(&mut self, world: &WorldRef<'_>) -> usize {
        self.inner.iter(world.inner).count()
    }
}

/// A persistent query shape for manual world access outside a scheduled
/// system. The state should be created against the world it will query.
pub struct QueryState<D, S: crate::Storage = crate::TableStorage, F: QueryFilter = ()>
where
    D: MutableQueryData<S>,
{
    inner: bevy_ecs::query::QueryState<D::Backend, F::Backend>,
    marker: PhantomData<(D, S, F)>,
}

impl<D: MutableQueryData<S>, S: crate::Storage, F: QueryFilter> QueryState<D, S, F> {
    pub fn new(world: &mut WorldMut<'_>) -> Self {
        Self {
            inner: world.inner.query_filtered::<D::Backend, F::Backend>(),
            marker: PhantomData,
        }
    }

    pub fn iter_mut<'w, 's>(
        &'s mut self,
        world: &'w mut WorldMut<'_>,
    ) -> impl Iterator<Item = D::MutItem<'w>> + 's
    where
        'w: 's,
    {
        self.inner.iter_mut(world.inner).map(D::map_mut)
    }

    /// Begin a parallel mutable visit over every matching entity. The query
    /// state refreshes archetype matches before the visit; result order and
    /// worker assignment are unspecified.
    pub fn par_iter_mut<'w, 's>(
        &'s mut self,
        world: &'w mut WorldMut<'_>,
    ) -> QueryParIterMut<'w, 's, D, S, F> {
        QueryParIterMut::from_backend(self.inner.par_iter_mut(world.inner))
    }

    /// Iterate over this query's values without mutating the world.
    pub fn iter<'w, 's>(
        &'s mut self,
        world: &'w WorldRef<'_>,
    ) -> impl Iterator<Item = D::Item<'w>> + 's
    where
        'w: 's,
    {
        self.inner.iter(world.inner).map(D::map_read)
    }

    /// Fetch one matching entity through a read-only world view.
    pub fn get<'w>(
        &mut self,
        world: &'w WorldRef<'_>,
        entity: Entity,
    ) -> Result<D::Item<'w>, QueryEntityError> {
        self.inner
            .get(world.inner, entity.backend())
            .map(D::map_read)
            .map_err(QueryEntityError::from_backend)
    }

    /// Iterate over all unique combinations without mutating the world.
    pub fn iter_combinations<'w, 's, const K: usize>(
        &'s mut self,
        world: &'w WorldRef<'_>,
    ) -> impl Iterator<Item = [D::Item<'w>; K]> + 's
    where
        'w: 's,
    {
        self.inner
            .iter_combinations::<K>(world.inner)
            .map(|items| items.map(D::map_read))
    }

    /// Iterate over every unique mutable combination of `K` matching
    /// entities. Each yielded combination contains distinct entities.
    pub fn iter_combinations_mut<'w, 's, const K: usize>(
        &'s mut self,
        world: &'w mut WorldMut<'_>,
    ) -> crate::QueryCombinationsMut<'w, 's, D, S, F, K>
    where
        'w: 's,
    {
        crate::QueryCombinationsMut {
            inner: self.inner.iter_combinations_mut::<K>(world.inner),
            marker: PhantomData,
        }
    }

    pub fn get_mut<'w, 's>(
        &'s mut self,
        world: &'w mut WorldMut<'_>,
        entity: Entity,
    ) -> Result<D::MutItem<'w>, QueryEntityError>
    where
        'w: 's,
    {
        self.inner
            .get_mut(world.inner, entity.backend())
            .map(D::map_mut)
            .map_err(QueryEntityError::from_backend)
    }

    pub fn get_many_mut<'w, const N: usize>(
        &'w mut self,
        world: &'w mut WorldMut<'_>,
        entities: [Entity; N],
    ) -> Result<[D::MutItem<'w>; N], QueryEntityError> {
        self.inner
            .get_many_mut(world.inner, entities.map(Entity::backend))
            .map(|items| items.map(D::map_mut))
            .map_err(QueryEntityError::from_backend)
    }

    pub fn iter_many_mut<'w, 's, 'e>(
        &'s mut self,
        world: &'w mut WorldMut<'_>,
        entities: &'e [Entity],
    ) -> QueryManyMut<'w, 's, 'e, D, S, F> {
        QueryManyMut {
            inner: self.inner.iter_many_mut(
                world.inner,
                super::query::BackendEntityIter(entities.iter().copied()),
            ),
            marker: PhantomData,
        }
    }

    /// Mutably visit each requested entity at most once in entity order,
    /// refreshing cached archetypes before access.
    pub fn iter_many_unique_mut<'w, 's>(
        &'s mut self,
        world: &'w mut WorldMut<'_>,
        entities: &'s UniqueEntities,
    ) -> impl Iterator<Item = Result<D::MutItem<'w>, QueryEntityError>> + 's
    where
        'w: 's,
    {
        self.inner
            .iter_many_unique_mut(world.inner, entities.backend())
            .map(|result| {
                result
                    .map(D::map_mut)
                    .map_err(QueryEntityError::from_backend)
            })
    }

    pub fn contains(&mut self, world: &mut WorldMut<'_>, entity: Entity) -> bool {
        self.inner.get_mut(world.inner, entity.backend()).is_ok()
    }

    /// Refresh the cached set of matching storage groups after the world has
    /// changed. Normal query operations perform this refresh automatically.
    pub fn update_archetypes(&mut self, world: &WorldRef<'_>) {
        self.inner.update_archetypes(world.inner);
    }

    pub fn is_empty(&mut self, world: &mut WorldMut<'_>) -> bool {
        self.inner.iter_mut(world.inner).next().is_none()
    }

    pub fn len(&mut self, world: &mut WorldMut<'_>) -> usize {
        self.inner.iter_mut(world.inner).count()
    }
}
