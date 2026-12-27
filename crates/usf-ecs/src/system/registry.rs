use core::{fmt, hash::Hash, marker::PhantomData};

use crate::{Entity, SystemInput};

/// A typed identity for a system registered in one world.
///
/// The identifier is only meaningful in the world that created it. Its input
/// and output parameters keep calls type-checked; the system itself remains
/// owned by that world.
pub struct SystemId<I: SystemInput = (), O = ()> {
    entity: Entity,
    marker: PhantomData<fn(I) -> O>,
}

impl<I: SystemInput, O> SystemId<I, O> {
    pub(crate) fn new(entity: Entity) -> Self {
        Self {
            entity,
            marker: PhantomData,
        }
    }

    /// The world entity that stores this registered system.
    pub fn entity(self) -> Entity {
        self.entity
    }

    /// Construct a typed system identity from its world entity.
    ///
    /// The world checks that the entity is a registered system with matching
    /// input and output types when the identity is run.
    pub fn from_entity(entity: Entity) -> Self {
        Self::new(entity)
    }

    pub(crate) fn backend(self) -> crate::__private::SystemId<I, O>
    where
        I: crate::__private::SystemInput,
    {
        crate::__private::SystemId::from_entity(self.entity.backend())
    }
}

impl<I: SystemInput, O> Copy for SystemId<I, O> {}

impl<I: SystemInput, O> Clone for SystemId<I, O> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<I: SystemInput, O> PartialEq for SystemId<I, O> {
    fn eq(&self, other: &Self) -> bool {
        self.entity == other.entity
    }
}

impl<I: SystemInput, O> Eq for SystemId<I, O> {}

impl<I: SystemInput, O> Hash for SystemId<I, O> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.entity.hash(state);
    }
}

impl<I: SystemInput, O> fmt::Debug for SystemId<I, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SystemId").field(&self.entity).finish()
    }
}

/// A tracked identity for a registered system. Cloning the handle keeps the
/// registration alive; dropping the final strong handle queues its cleanup.
///
/// The handle does not borrow a world. Use [`SystemHandle::id`] with the world
/// that created it while a strong handle is still alive.
pub struct SystemHandle<I: SystemInput + crate::__private::SystemInput, O> {
    inner: crate::__private::SystemHandle<I, O>,
}

impl<I: SystemInput + crate::__private::SystemInput, O> SystemHandle<I, O> {
    pub(crate) fn new(inner: crate::__private::SystemHandle<I, O>) -> Self {
        Self { inner }
    }

    /// The world entity that stores this registered system.
    pub fn entity(&self) -> Entity {
        Entity::from_backend(self.inner.entity())
    }

    /// Return the typed, non-owning identity used to run this system.
    pub fn id(&self) -> SystemId<I, O> {
        SystemId::new(self.entity())
    }

    /// Whether this handle currently keeps the system registration alive.
    pub fn is_strong(&self) -> bool {
        matches!(self.inner, crate::__private::SystemHandle::Strong(_))
    }
}

impl<I: SystemInput + crate::__private::SystemInput, O> Clone for SystemHandle<I, O> {
    fn clone(&self) -> Self {
        Self::new(self.inner.clone())
    }
}

impl<I: SystemInput + crate::__private::SystemInput, O> fmt::Debug for SystemHandle<I, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemHandle")
            .field("entity", &self.entity())
            .field("strong", &self.is_strong())
            .finish()
    }
}

impl<I: SystemInput + crate::__private::SystemInput, O> PartialEq for SystemHandle<I, O> {
    fn eq(&self, other: &Self) -> bool {
        self.entity() == other.entity()
    }
}

impl<I: SystemInput + crate::__private::SystemInput, O> Eq for SystemHandle<I, O> {}

impl<I: SystemInput + crate::__private::SystemInput, O> Hash for SystemHandle<I, O> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.entity().hash(state);
    }
}

/// A failure while running a registered system.
///
/// The concrete diagnostic is retained from the backend, while the error
/// type itself remains a USF type so callers do not depend on Bevy paths.
pub struct RegisteredSystemError<I: SystemInput + crate::__private::SystemInput, O> {
    inner: crate::__private::RegisteredSystemError<I, O>,
}

impl<I: SystemInput + crate::__private::SystemInput, O> RegisteredSystemError<I, O> {
    pub(crate) fn new(inner: crate::__private::RegisteredSystemError<I, O>) -> Self {
        Self { inner }
    }
}

impl<I: SystemInput + crate::__private::SystemInput, O> fmt::Debug for RegisteredSystemError<I, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

impl<I: SystemInput + crate::__private::SystemInput, O> fmt::Display
    for RegisteredSystemError<I, O>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.inner, f)
    }
}

impl<I: SystemInput + crate::__private::SystemInput, O> core::error::Error
    for RegisteredSystemError<I, O>
{
}

/// A system removed from a world's registry, retaining its initialized state.
pub struct RemovedSystem<I: SystemInput + crate::__private::SystemInput, O> {
    initialized: bool,
    inner: crate::__private::BoxedSystem<I, O>,
}

impl<I: SystemInput + crate::__private::SystemInput, O> RemovedSystem<I, O> {
    pub(crate) fn new(initialized: bool, inner: crate::__private::BoxedSystem<I, O>) -> Self {
        Self { initialized, inner }
    }

    /// Whether this system has already completed initialization.
    pub fn initialized(&self) -> bool {
        self.initialized
    }

    /// Run the removed system against a world while retaining its local state.
    pub fn run<'i>(
        &mut self,
        input: <I as SystemInput>::Inner<'i>,
        world: &mut crate::WorldMut<'_>,
    ) -> Result<O, SystemRunError>
    where
        I: 'static,
        O: 'static,
        for<'a> I: crate::__private::SystemInput<Inner<'a> = <I as SystemInput>::Inner<'a>>,
    {
        if !self.initialized {
            self.inner.initialize(world.inner);
            self.initialized = true;
        }
        self.inner
            .run(input, world.inner)
            .map_err(SystemRunError::new)
    }
}

/// A system execution failure without a backend error type in the public API.
pub struct SystemRunError {
    inner: crate::__private::RunSystemError,
}

impl SystemRunError {
    pub(crate) fn new(inner: crate::__private::RunSystemError) -> Self {
        Self { inner }
    }
}

impl fmt::Debug for SystemRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

impl fmt::Display for SystemRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.inner, f)
    }
}

impl core::error::Error for SystemRunError {}
