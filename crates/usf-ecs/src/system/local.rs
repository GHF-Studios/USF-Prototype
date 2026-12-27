use core::ops::{Deref, DerefMut};

use crate::WorldMut;

/// Supplies the initial value for a system-local state parameter.
///
/// `Default` values implement this automatically. Implement this trait when
/// initialization needs to inspect or mutate the world.
pub trait LocalState: Send + 'static {
    fn initialize(world: &mut WorldMut<'_>) -> Self;
}

impl<T: Default + Send + 'static> LocalState for T {
    fn initialize(_: &mut WorldMut<'_>) -> Self {
        Self::default()
    }
}

struct LocalStorage<T: LocalState>(T);

impl<T: LocalState> bevy_ecs::world::FromWorld for LocalStorage<T> {
    fn from_world(world: &mut bevy_ecs::world::World) -> Self {
        Self(T::initialize(&mut WorldMut::from_backend(world)))
    }
}

/// State initialized once per system and retained between executions.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Local<'s, T: LocalState> {
    inner: bevy_ecs::system::Local<'s, LocalStorage<T>>,
}
impl<T: LocalState> Deref for Local<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner.0
    }
}
impl<T: LocalState> DerefMut for Local<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner.0
    }
}
