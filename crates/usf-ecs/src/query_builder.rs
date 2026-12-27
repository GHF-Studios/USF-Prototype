use crate::{Component, ComponentType, QueryData, QueryFilter, Storage};
use core::marker::PhantomData;

/// Configures runtime filters for a statically typed [`crate::Query`] system
/// parameter. Its query data type stays fixed; this builder only adds access
/// and filter constraints.
pub struct QueryParamBuilder<D, S: Storage, F: QueryFilter, C> {
    configure: C,
    marker: PhantomData<fn() -> (D, S, F)>,
}

impl<D: QueryData<S>, S: Storage, F: QueryFilter, C> QueryParamBuilder<D, S, F, C> {
    /// Create a builder whose callback runs once while the system parameter
    /// state is initialized against its world.
    pub fn new(configure: C) -> Self
    where
        C: for<'w> FnOnce(&mut QueryBuilder<'w, D, S, F>),
    {
        Self {
            configure,
            marker: PhantomData,
        }
    }
}

/// The USF-facing, typed subset of Bevy's runtime query builder.
pub struct QueryBuilder<'w, D, S: Storage, F: QueryFilter>
where
    D: QueryData<S>,
{
    inner: bevy_ecs::query::QueryBuilder<'w, D::Backend, F::Backend>,
    marker: PhantomData<fn() -> (D, S, F)>,
}

impl<'w, D: QueryData<S>, S: Storage, F: QueryFilter> QueryBuilder<'w, D, S, F> {
    /// Require the entity to have this component payload.
    pub fn with<T: ComponentType>(&mut self) -> &mut Self {
        self.with_storage::<T, crate::TableStorage>()
    }

    /// Require the entity to have a component payload in the selected storage.
    pub fn with_storage<T: ComponentType, CS: Storage>(&mut self) -> &mut Self {
        self.inner.with::<Component<T, CS>>();
        self
    }

    /// Require the entity to lack this component payload.
    pub fn without<T: ComponentType>(&mut self) -> &mut Self {
        self.without_storage::<T, crate::TableStorage>()
    }

    /// Require the entity to lack a component payload in the selected storage.
    pub fn without_storage<T: ComponentType, CS: Storage>(&mut self) -> &mut Self {
        self.inner.without::<Component<T, CS>>();
        self
    }

    /// Add a USF query filter to the runtime access contract.
    pub fn filter<G: QueryFilter>(&mut self) -> &mut Self {
        self.inner.filter::<G::Backend>();
        self
    }
}

#[allow(unsafe_code)]
// SAFETY: the callback only configures a backend QueryBuilder for the same
// statically declared query data and filter types. Bevy validates the access
// contract while building QueryState.
unsafe impl<'w, 's, D, S, F, C>
    bevy_ecs::system::SystemParamBuilder<bevy_ecs::system::Query<'w, 's, D::Backend, F::Backend>>
    for QueryParamBuilder<D, S, F, C>
where
    D: QueryData<S> + 'static,
    S: Storage,
    F: QueryFilter + 'static,
    C: for<'q> FnOnce(&mut QueryBuilder<'q, D, S, F>),
{
    fn build(
        self,
        world: &mut bevy_ecs::world::World,
    ) -> bevy_ecs::query::QueryState<D::Backend, F::Backend> {
        let mut inner = bevy_ecs::query::QueryBuilder::<D::Backend, F::Backend>::new(world);
        let mut builder = QueryBuilder {
            inner,
            marker: PhantomData,
        };
        (self.configure)(&mut builder);
        inner = builder.inner;
        inner.build()
    }
}
