use bevy_ecs::change_detection::{DetectChanges as _, DetectChangesMut as _};
use core::ops::{Deref, DerefMut};

/// A resource stored by the ECS. The wrapped value itself is not a backend resource.
#[repr(transparent)]
// The backend derive installs its resource marker and lifecycle hooks on this
// carrier. A plain marker-trait implementation is insufficient for lookup.
#[derive(bevy_ecs::resource::Resource)]
pub struct Resource<T>(pub(crate) T);

impl<T> Resource<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }
    pub fn into_inner(self) -> T {
        self.0
    }
    pub fn as_inner(&self) -> &T {
        &self.0
    }
}

/// Read access to a wrapped resource.
#[derive(bevy_ecs::system::SystemParam)]
pub struct ResourceRef<'w, T: Send + Sync + 'static> {
    pub(crate) inner: bevy_ecs::system::Res<'w, Resource<T>>,
}
impl<T: Send + Sync + 'static> Deref for ResourceRef<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner.as_ref().0
    }
}
impl<T: Send + Sync + 'static> ResourceRef<'_, T> {
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }
}

/// Mutable access to a wrapped resource.
#[derive(bevy_ecs::system::SystemParam)]
pub struct ResourceMut<'w, T: Send + Sync + 'static> {
    pub(crate) inner: bevy_ecs::system::ResMut<'w, Resource<T>>,
}
impl<T: Send + Sync + 'static> Deref for ResourceMut<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner.as_ref().0
    }
}
impl<T: Send + Sync + 'static> DerefMut for ResourceMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner.as_mut().0
    }
}
impl<T: Send + Sync + 'static> ResourceMut<'_, T> {
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }
    pub fn set_changed(&mut self) {
        self.inner.set_changed();
    }
}

/// Mutable resource access returned by a world view.
pub struct WorldResourceMut<'w, T> {
    inner: bevy_ecs::change_detection::Mut<'w, Resource<T>>,
}

/// Shared resource access returned by a world view, including change ticks.
pub struct WorldResourceRef<'w, T> {
    inner: bevy_ecs::change_detection::Ref<'w, Resource<T>>,
}

impl<'w, T> WorldResourceRef<'w, T> {
    pub(crate) fn new(inner: bevy_ecs::change_detection::Ref<'w, Resource<T>>) -> Self {
        Self { inner }
    }

    pub fn into_inner(self) -> &'w T {
        &self.inner.into_inner().0
    }

    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }

    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }

    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }
}

impl<T> Deref for WorldResourceRef<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner.0
    }
}

/// Read access to a thread-affine world value.
#[derive(bevy_ecs::system::SystemParam)]
pub struct LocalResourceRef<'w, T: 'static> {
    inner: bevy_ecs::system::NonSend<'w, T>,
}
impl<T: 'static> Deref for LocalResourceRef<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner
    }
}
impl<T: 'static> LocalResourceRef<'_, T> {
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }
}

/// Mutable access to a thread-affine world value.
#[derive(bevy_ecs::system::SystemParam)]
pub struct LocalResourceMut<'w, T: 'static> {
    inner: bevy_ecs::system::NonSendMut<'w, T>,
}
impl<T: 'static> Deref for LocalResourceMut<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner
    }
}
impl<T: 'static> DerefMut for LocalResourceMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}
impl<T: 'static> LocalResourceMut<'_, T> {
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
    pub fn set_changed(&mut self) {
        self.inner.set_changed();
    }
    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }
}

/// Mutable local-resource access returned by a world view.
pub struct WorldLocalResourceMut<'w, T> {
    inner: bevy_ecs::change_detection::Mut<'w, T>,
}

/// Shared resource parameter using Bevy's familiar authoring name.
pub type Res<'w, T> = ResourceRef<'w, T>;

/// Mutable resource parameter using Bevy's familiar authoring name.
pub type ResMut<'w, T> = ResourceMut<'w, T>;

/// Shared thread-affine resource parameter using Bevy's familiar authoring name.
pub type NonSend<'w, T> = LocalResourceRef<'w, T>;

/// Mutable thread-affine resource parameter using Bevy's familiar authoring name.
pub type NonSendMut<'w, T> = LocalResourceMut<'w, T>;
impl<'w, T> WorldLocalResourceMut<'w, T> {
    pub(crate) fn new(inner: bevy_ecs::change_detection::Mut<'w, T>) -> Self {
        Self { inner }
    }
}
impl<T> Deref for WorldLocalResourceMut<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner
    }
}
impl<T> DerefMut for WorldLocalResourceMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}
impl<T> WorldLocalResourceMut<'_, T> {
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
    pub fn set_changed(&mut self) {
        self.inner.set_changed();
    }
    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }
}
impl<'w, T> WorldResourceMut<'w, T> {
    pub(crate) fn new(inner: bevy_ecs::change_detection::Mut<'w, Resource<T>>) -> Self {
        Self { inner }
    }
}
impl<T> Deref for WorldResourceMut<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner.0
    }
}
impl<T> DerefMut for WorldResourceMut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner.0
    }
}
impl<T> WorldResourceMut<'_, T> {
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }
    pub fn set_changed(&mut self) {
        self.inner.set_changed();
    }
    pub fn last_changed(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(self.inner.last_changed())
    }
}
