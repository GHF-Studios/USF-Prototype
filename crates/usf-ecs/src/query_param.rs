use crate::{MutableQueryData, QueryData, QueryFilter};
use core::marker::PhantomData;

/// A query parameter that requires exactly one match. A cardinality failure
/// follows the scheduler's normal system-parameter validation behavior.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Single<'w, 's, D, S: crate::Storage = crate::TableStorage, F: QueryFilter = ()>
where
    D: MutableQueryData<S>,
{
    inner: bevy_ecs::system::Single<
        'w,
        's,
        <D as crate::__private::QueryDataBackend<S>>::Backend,
        <F as QueryFilter>::Backend,
    >,
    marker: PhantomData<(D, S, F)>,
}

impl<'w, 's, D: MutableQueryData<S>, S: crate::Storage, F: QueryFilter> Single<'w, 's, D, S, F> {
    pub fn into_inner(self) -> D::MutItem<'w>
    where
        D::Backend: 'w + 's,
    {
        D::map_mut(self.inner.into_inner())
    }
}

/// A query parameter that requires at least one match and exposes mutable
/// iteration over its authored query data.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Populated<'w, 's, D, S: crate::Storage = crate::TableStorage, F: QueryFilter = ()>
where
    D: QueryData<S>,
{
    inner: bevy_ecs::system::Populated<
        'w,
        's,
        <D as crate::__private::QueryDataBackend<S>>::Backend,
        <F as QueryFilter>::Backend,
    >,
    marker: PhantomData<(D, S, F)>,
}

impl<'w, 's, D: QueryData<S>, S: crate::Storage, F: QueryFilter> Populated<'w, 's, D, S, F> {
    /// Visit matching query data through shared references.
    pub fn iter(&self) -> impl Iterator<Item = D::Item<'_>> + '_ {
        self.inner.iter().map(D::map_read)
    }

    /// Fetch matching query data for one entity through shared references.
    pub fn get(&self, entity: crate::Entity) -> Option<D::Item<'_>> {
        self.inner.get(entity.backend()).ok().map(D::map_read)
    }

    /// A populated query always contains at least one match.
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// Count currently matching entities.
    pub fn len(&self) -> usize {
        self.inner.iter().count()
    }

    /// Fetch the only matching item when this query has exactly one match.
    /// Since `Populated` already guarantees at least one match, the only
    /// possible cardinality failure is `Multiple`.
    pub fn single(&self) -> Result<D::Item<'_>, crate::QueryCardinalityError> {
        self.inner
            .single()
            .map(D::map_read)
            .map_err(|error| match error {
                bevy_ecs::query::QuerySingleError::NoEntities(_) => {
                    crate::QueryCardinalityError::Empty
                }
                bevy_ecs::query::QuerySingleError::MultipleEntities(_) => {
                    crate::QueryCardinalityError::Multiple
                }
            })
    }
}

impl<'w, 's, D: MutableQueryData<S>, S: crate::Storage, F: QueryFilter> Populated<'w, 's, D, S, F> {
    pub fn iter_mut(&mut self) -> impl Iterator<Item = D::MutItem<'_>> + '_ {
        self.inner.iter_mut().map(D::map_mut)
    }

    pub fn get_mut(&mut self, entity: crate::Entity) -> Option<D::MutItem<'_>> {
        self.inner.get_mut(entity.backend()).ok().map(D::map_mut)
    }

    /// Fetch the only matching item mutably when this query has exactly one
    /// match. Since `Populated` already guarantees at least one match, the
    /// only possible cardinality failure is `Multiple`.
    pub fn single_mut(&mut self) -> Result<D::MutItem<'_>, crate::QueryCardinalityError> {
        self.inner
            .single_mut()
            .map(D::map_mut)
            .map_err(|error| match error {
                bevy_ecs::query::QuerySingleError::NoEntities(_) => {
                    crate::QueryCardinalityError::Empty
                }
                bevy_ecs::query::QuerySingleError::MultipleEntities(_) => {
                    crate::QueryCardinalityError::Multiple
                }
            })
    }
}
