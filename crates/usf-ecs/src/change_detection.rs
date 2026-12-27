use crate::{Component, ComponentType, Entity, Storage, TableStorage};
use bevy_ecs::change_detection::DetectChanges as _;
use core::ops::Deref;

/// A change-detection tick value that does not expose the backend tick type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChangeTick(u32);

impl ChangeTick {
    /// Constructs a tick value captured from this world's current session.
    pub const fn from_u32(value: u32) -> Self {
        Self(value)
    }

    pub(crate) fn from_backend(tick: bevy_ecs::change_detection::Tick) -> Self {
        Self(tick.get())
    }

    /// Numeric value of this tick in the current world session.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// A world-issued request to clamp stale change-detection ticks.
///
/// A value can only be obtained when the world reaches Bevy's periodic
/// maintenance threshold; callers cannot manufacture maintenance events.
#[derive(Debug, Clone, Copy)]
pub struct CheckChangeTicks {
    inner: bevy_ecs::change_detection::CheckChangeTicks,
}

impl CheckChangeTicks {
    pub(crate) fn from_backend(inner: bevy_ecs::change_detection::CheckChangeTicks) -> Self {
        Self { inner }
    }

    pub(crate) fn into_backend(self) -> bevy_ecs::change_detection::CheckChangeTicks {
        self.inner
    }

    /// Tick used by the world to clamp old change-detection values.
    pub fn present_tick(self) -> ChangeTick {
        ChangeTick::from_backend(self.inner.present_tick())
    }
}

/// A shared component reference with Bevy-style change detection.
pub struct ComponentRef<'w, T> {
    inner: bevy_ecs::change_detection::Ref<'w, T>,
}

impl<'w, T> ComponentRef<'w, T> {
    pub(crate) fn new(inner: bevy_ecs::change_detection::Ref<'w, T>) -> Self {
        Self { inner }
    }

    pub fn into_inner(self) -> &'w T {
        self.inner.into_inner()
    }

    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }

    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }

    pub fn last_changed(&self) -> ChangeTick {
        ChangeTick::from_backend(self.inner.last_changed())
    }
}

impl<T> Deref for ComponentRef<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

/// Bevy-shaped name for a change-detecting shared component query item.
pub type Ref<'w, T> = ComponentRef<'w, T>;

/// Bevy-shaped name for a mutable change-detecting component query item.
pub type Mut<'w, T, S = TableStorage> = crate::ComponentMut<'w, T, S>;

/// Entities whose component of type `T` was removed since this system last
/// read the stream. Each system owns an independent cursor, like a message reader.
#[derive(bevy_ecs::system::SystemParam)]
pub struct RemovedComponents<'w, 's, T: ComponentType, S: Storage = TableStorage> {
    inner: bevy_ecs::lifecycle::RemovedComponents<'w, 's, Component<T, S>>,
}

impl<T: ComponentType, S: Storage> RemovedComponents<'_, '_, T, S> {
    pub fn read(&mut self) -> impl Iterator<Item = Entity> + '_ {
        self.inner.read().map(Entity::from_backend)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn clear(&mut self) {
        self.inner.clear();
    }
}
