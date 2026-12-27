use crate::{WorldMut, WorldRef};

mod deferred;
mod from_world;
mod input;
mod local;
mod metadata;
mod param;
mod registry;

pub use deferred::{Deferred, SystemBuffer};
pub use from_world::FromWorld;
/// A value accepted as a system parameter by the USF scheduling surface.
/// Backend scheduling and access analysis are implemented by the ECS substrate.
pub use input::{FromInput, In, InMut, InRef, StaticSystemInput, SystemInput};
pub use local::{Local, LocalState};
pub use metadata::{SystemChangeTick, SystemName};
pub use param::{
    If, ParamBuilder, ParamSet, ReadOnlySystemParam, StaticSystemParam, SystemParam,
    SystemParamBuilder, SystemParamError, SystemState,
};
pub use registry::{RegisteredSystemError, RemovedSystem, SystemHandle, SystemId, SystemRunError};

/// Flags describing a system's runtime requirements and deferred state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SystemFlags(u8);

impl SystemFlags {
    /// The system contains parameters that must remain on the main thread.
    pub const NON_SEND: Self = Self(1 << 0);
    /// The system owns deferred command buffers.
    pub const DEFERRED: Self = Self(1 << 2);

    fn from_backend(flags: crate::__private::SystemStateFlags) -> Self {
        Self(flags.bits())
    }

    /// The underlying bit representation, useful for diagnostics.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Whether all requested flags are set.
    pub const fn contains(self, flags: Self) -> bool {
        self.0 & flags.0 == flags.0
    }

    /// Whether any requested flag is set.
    pub const fn intersects(self, flags: Self) -> bool {
        self.0 & flags.0 != 0
    }

    /// Whether no flags are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Bevy-shaped name for system runtime flags.
pub type SystemStateFlags = SystemFlags;

/// Conversion from authored functions and systems to scheduled systems.
/// Fluent adapters are available through this USF-facing trait.
pub trait IntoSystem<In: SystemInput + crate::__private::SystemInput, Out, Marker>:
    crate::__private::IntoSystem<In, Out, Marker>
{
    fn into_system(this: Self) -> <Self as crate::__private::IntoSystem<In, Out, Marker>>::System
    where
        Self: Sized,
    {
        crate::__private::IntoSystem::into_system(this)
    }

    fn pipe<B, BIn, BOut, MarkerB>(self, system: B) -> crate::__private::IntoPipeSystem<Self, B>
    where
        Self: Sized,
        Out: 'static,
        B: crate::__private::IntoSystem<BIn, BOut, MarkerB>,
        for<'a> BIn: SystemInput<Inner<'a> = Out> + crate::__private::SystemInput<Inner<'a> = Out>,
    {
        crate::__private::IntoSystem::pipe(self, system)
    }

    fn map<T, F>(self, f: F) -> crate::__private::IntoAdapterSystem<F, Self>
    where
        Self: Sized,
        F: Send + Sync + 'static + FnMut(Out) -> T,
    {
        crate::__private::IntoSystem::map(self, f)
    }

    fn with_input<T>(
        self,
        value: T,
    ) -> crate::__private::WithInputWrapper<
        <Self as crate::__private::IntoSystem<In, Out, Marker>>::System,
        T,
    >
    where
        Self: Sized,
        for<'i> In: SystemInput<Inner<'i> = &'i mut T>
            + crate::__private::SystemInput<Inner<'i> = &'i mut T>,
        T: Send + Sync + 'static,
    {
        crate::__private::IntoSystem::with_input(self, value)
    }

    /// Build a mutable system input from the world when the system
    /// initializes, then reuse that value on each run.
    fn with_input_from<T>(
        self,
    ) -> crate::__private::WithInputFromWrapper<
        <Self as crate::__private::IntoSystem<In, Out, Marker>>::System,
        T,
    >
    where
        Self: Sized,
        for<'i> In: SystemInput<Inner<'i> = &'i mut T>
            + crate::__private::SystemInput<Inner<'i> = &'i mut T>,
        T: crate::__private::BackendFromWorld,
    {
        crate::__private::IntoSystem::with_input_from(self)
    }

    fn system_type_id(&self) -> core::any::TypeId {
        crate::__private::IntoSystem::system_type_id(self)
    }
}

impl<In: SystemInput + crate::__private::SystemInput, Out, Marker, T> IntoSystem<In, Out, Marker>
    for T
where
    T: crate::__private::IntoSystem<In, Out, Marker>,
{
}

/// Input passed to `System::run` for the given system type.
pub type SystemIn<'i, S> =
    <<S as crate::__private::System>::In as crate::__private::SystemInput>::Inner<'i>;

/// A stateful executable system. This exposes the safe lifecycle operations
/// used directly by Bevy while taking USF world and input types at the edge.
pub trait System: crate::__private::System
where
    <Self as crate::__private::System>::In: SystemInput,
    for<'i> <Self as crate::__private::System>::In: crate::__private::SystemInput<
            Inner<'i> = <<Self as crate::__private::System>::In as SystemInput>::Inner<'i>,
        >,
{
    fn name(&self) -> String {
        crate::__private::System::name(self).to_string()
    }

    fn system_type(&self) -> core::any::TypeId {
        crate::__private::System::system_type(self)
    }

    fn flags(&self) -> SystemFlags {
        SystemFlags::from_backend(crate::__private::System::flags(self))
    }

    fn is_send(&self) -> bool {
        crate::__private::System::is_send(self)
    }

    fn has_deferred(&self) -> bool {
        crate::__private::System::has_deferred(self)
    }

    fn initialize(&mut self, world: &mut WorldMut<'_>) -> crate::__private::SystemAccess {
        crate::__private::System::initialize(self, world.inner)
    }

    fn run(
        &mut self,
        input: SystemIn<'_, Self>,
        world: &mut WorldMut<'_>,
    ) -> Result<<Self as crate::__private::System>::Out, crate::__private::RunSystemError> {
        crate::__private::System::run(self, input, world.inner)
    }

    fn run_without_applying_deferred(
        &mut self,
        input: SystemIn<'_, Self>,
        world: &mut WorldMut<'_>,
    ) -> Result<<Self as crate::__private::System>::Out, crate::__private::RunSystemError> {
        crate::__private::System::run_without_applying_deferred(self, input, world.inner)
    }

    fn apply_deferred(&mut self, world: &mut WorldMut<'_>) {
        crate::__private::System::apply_deferred(self, world.inner);
    }

    fn queue_deferred(&mut self, world: crate::DeferredWorld<'_>) {
        crate::__private::System::queue_deferred(self, world.into_backend());
    }

    fn check_change_tick(&mut self, check: crate::CheckChangeTicks) {
        crate::__private::System::check_change_tick(self, check.into_backend());
    }

    fn get_last_run(&self) -> crate::ChangeTick {
        crate::ChangeTick::from_backend(crate::__private::System::get_last_run(self))
    }

    fn set_last_run(&mut self, last_run: crate::ChangeTick) {
        crate::__private::System::set_last_run(
            self,
            crate::__private::BackendTick::new(last_run.get()),
        );
    }
}

impl<T> System for T
where
    T: crate::__private::System,
    <T as crate::__private::System>::In: SystemInput,
    for<'i> <T as crate::__private::System>::In: crate::__private::SystemInput<
            Inner<'i> = <<T as crate::__private::System>::In as SystemInput>::Inner<'i>,
        >,
{
}

/// A system whose scheduled/manual execution only reads world state.
pub trait ReadOnlySystem: System + crate::__private::ReadOnlySystem
where
    <Self as crate::__private::System>::In: SystemInput,
    for<'i> <Self as crate::__private::System>::In: crate::__private::SystemInput<
            Inner<'i> = <<Self as crate::__private::System>::In as SystemInput>::Inner<'i>,
        >,
{
    fn run_readonly(
        &mut self,
        input: SystemIn<'_, Self>,
        world: &WorldRef<'_>,
    ) -> Result<<Self as crate::__private::System>::Out, crate::__private::RunSystemError> {
        crate::__private::ReadOnlySystem::run_readonly(self, input, world.inner)
    }
}

impl<T> ReadOnlySystem for T
where
    T: System + crate::__private::ReadOnlySystem,
    <T as crate::__private::System>::In: SystemInput,
    for<'i> <T as crate::__private::System>::In: crate::__private::SystemInput<
            Inner<'i> = <<T as crate::__private::System>::In as SystemInput>::Inner<'i>,
        >,
{
}
