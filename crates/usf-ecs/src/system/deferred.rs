use crate::{DeferredWorld, FromWorld, WorldMut};
use core::ops::{Deref, DerefMut};

/// System-local state that batches work for the next deferred-application
/// point. Implement `queue` using the restricted USF `DeferredWorld` surface.
pub trait SystemBuffer: FromWorld + Send + 'static {
    /// Apply queued work through deferred world access.
    fn queue(&mut self, world: &mut DeferredWorld<'_>);

    /// Apply the buffer at a synchronization point with exclusive world access.
    /// The default preserves the same deferred-world authoring contract.
    fn apply(&mut self, world: &mut WorldMut<'_>) {
        self.queue(&mut world.deferred());
    }
}

struct BackendBuffer<T>(T);

impl<T: SystemBuffer> bevy_ecs::world::FromWorld for BackendBuffer<T> {
    fn from_world(world: &mut bevy_ecs::world::World) -> Self {
        Self(T::from_world(&mut WorldMut::from_backend(world)))
    }
}

impl<T: SystemBuffer> bevy_ecs::system::SystemBuffer for BackendBuffer<T> {
    fn apply(
        &mut self,
        _system_meta: &bevy_ecs::system::SystemMeta,
        world: &mut bevy_ecs::world::World,
    ) {
        self.0.apply(&mut WorldMut::from_backend(world));
    }

    fn queue(
        &mut self,
        _system_meta: &bevy_ecs::system::SystemMeta,
        world: bevy_ecs::world::DeferredWorld<'_>,
    ) {
        self.0.queue(&mut DeferredWorld::new(world));
    }
}

/// A system parameter that provides mutable access to a custom deferred buffer.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Deferred<'s, T: SystemBuffer> {
    inner: bevy_ecs::system::Deferred<'s, BackendBuffer<T>>,
}

impl<T: SystemBuffer> Deref for Deferred<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner.0
    }
}

impl<T: SystemBuffer> DerefMut for Deferred<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner.0
    }
}

impl<T: SystemBuffer> Deferred<'_, T> {
    /// Reborrow this parameter for a shorter scope.
    pub fn reborrow(&mut self) -> Deferred<'_, T> {
        Deferred {
            inner: self.inner.reborrow(),
        }
    }
}
