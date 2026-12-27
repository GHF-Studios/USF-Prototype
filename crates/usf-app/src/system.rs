use crate::{
    App, BuiltInSchedule, ScheduleCleanupPolicy, ScheduleEditError, ScheduleExecutor,
    ScheduleExecutorError, ScheduleIdentity, ScheduleInspection,
};
use usf_ecs::{BackendScheduleLabel, BackendSystemSet, SystemSet};

/// A system or system composition accepted by the application scheduler.
/// Backend scheduling conversion stays in this module.
pub trait SystemFunction<Marker> {
    #[doc(hidden)]
    fn register(self, app: &mut App, schedule: BuiltInSchedule);
    #[doc(hidden)]
    fn register_label<L: usf_ecs::ScheduleLabel>(self, app: &mut App, schedule: L);
    #[doc(hidden)]
    fn register_sub_app_label<L: usf_ecs::ScheduleLabel>(
        self,
        app: &mut crate::SubApp,
        schedule: L,
    );
    #[doc(hidden)]
    fn register_sub_app_schedule(self, app: &mut crate::SubApp, schedule: BuiltInSchedule);
}

/// A whole-world system authored against [`usf_ecs::WorldMut`] rather than a
/// set of individual system parameters. This is the USF form of an exclusive
/// ECS system; it participates in ordinary schedule composition and ordering.
pub struct ExclusiveSystem<F>(F);

/// Adapt a whole-world function for use with `App::add_systems` or
/// `SubApp::add_systems`.
pub fn exclusive_system<F>(system: F) -> ExclusiveSystem<F>
where
    F: for<'w> FnMut(&mut usf_ecs::WorldMut<'w>) + Send + Sync + 'static,
{
    ExclusiveSystem(system)
}

#[doc(hidden)]
pub struct ExclusiveSystemMarker;

impl<F> IntoSystemConfigs<ExclusiveSystemMarker> for ExclusiveSystem<F>
where
    F: for<'w> FnMut(&mut usf_ecs::WorldMut<'w>) + Send + Sync + 'static,
{
    fn into_usf_configs(self) -> SystemConfigs {
        let mut system = self.0;
        let backend_system = move |world: &mut bevy_ecs::world::World| {
            let mut view = usf_ecs::__private::world_mut_from_backend(world);
            system(&mut view);
        };
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::into_configs(backend_system),
        }
    }
}

impl<F> SystemFunction<ExclusiveSystemMarker> for ExclusiveSystem<F>
where
    F: for<'w> FnMut(&mut usf_ecs::WorldMut<'w>) + Send + Sync + 'static,
{
    fn register(self, app: &mut App, schedule: BuiltInSchedule) {
        self.into_usf_configs().register(app, schedule);
    }

    fn register_label<L: usf_ecs::ScheduleLabel>(self, app: &mut App, schedule: L) {
        self.into_usf_configs().register_label(app, schedule);
    }

    fn register_sub_app_label<L: usf_ecs::ScheduleLabel>(
        self,
        app: &mut crate::SubApp,
        schedule: L,
    ) {
        self.into_usf_configs()
            .register_sub_app_label(app, schedule);
    }

    fn register_sub_app_schedule(self, app: &mut crate::SubApp, schedule: BuiltInSchedule) {
        self.into_usf_configs()
            .register_sub_app_schedule(app, schedule);
    }
}

/// A built-in or authored schedule accepted by one `add_systems` method.
#[doc(hidden)]
pub trait ScheduleTarget: Sized {
    #[doc(hidden)]
    fn backend_label(self) -> ScheduleIdentity;
    fn add_to_app<Marker, F: SystemFunction<Marker>>(self, app: &mut App, systems: F);
    fn add_to_sub_app<Marker, F: SystemFunction<Marker>>(self, app: &mut crate::SubApp, systems: F);
    fn configure_app(self, app: &mut App, sets: SystemSetConfigs);
    fn configure_sub_app(self, app: &mut crate::SubApp, sets: SystemSetConfigs);
    fn ignore_ambiguity_in_app<A: SystemSet, B: SystemSet>(self, app: &mut App, a: A, b: B);
    fn ignore_ambiguity_in_sub_app<A: SystemSet, B: SystemSet>(
        self,
        app: &mut crate::SubApp,
        a: A,
        b: B,
    );
    fn remove_systems_in_set<S: SystemSet>(
        self,
        app: &mut App,
        set: S,
        policy: ScheduleCleanupPolicy,
    ) -> Result<usize, ScheduleEditError>;
    fn remove_systems_in_set_from_sub_app<S: SystemSet>(
        self,
        app: &mut crate::SubApp,
        set: S,
        policy: ScheduleCleanupPolicy,
    ) -> Result<usize, ScheduleEditError>;
    fn init_app(self, app: &mut App);
    fn run_app(self, app: &mut App);
    fn run_sub_app(self, app: &mut crate::SubApp);
    fn set_executor_app(
        self,
        app: &mut App,
        executor: ScheduleExecutor,
    ) -> Result<(), ScheduleExecutorError>;
    fn set_executor_sub_app(
        self,
        app: &mut crate::SubApp,
        executor: ScheduleExecutor,
    ) -> Result<(), ScheduleExecutorError>;
    #[doc(hidden)]
    fn inspect_app(self, app: &App) -> Option<ScheduleInspection>;
    #[doc(hidden)]
    fn inspect_sub_app(self, app: &crate::SubApp) -> Option<ScheduleInspection>;
}

impl ScheduleTarget for BuiltInSchedule {
    fn backend_label(self) -> ScheduleIdentity {
        BuiltInSchedule::backend_label(self)
    }

    fn add_to_app<Marker, F: SystemFunction<Marker>>(self, app: &mut App, systems: F) {
        systems.register(app, self);
    }

    fn add_to_sub_app<Marker, F: SystemFunction<Marker>>(
        self,
        app: &mut crate::SubApp,
        systems: F,
    ) {
        systems.register_sub_app_schedule(app, self);
    }

    fn configure_app(self, app: &mut App, sets: SystemSetConfigs) {
        app.inner
            .configure_sets(self.backend_label().backend(), sets.inner);
    }

    fn configure_sub_app(self, app: &mut crate::SubApp, sets: SystemSetConfigs) {
        app.inner
            .configure_sets(self.backend_label().backend(), sets.inner);
    }

    fn ignore_ambiguity_in_app<A: SystemSet, B: SystemSet>(self, app: &mut App, a: A, b: B) {
        app.inner.ignore_ambiguity(
            self.backend_label().backend(),
            BackendSystemSet(a),
            BackendSystemSet(b),
        );
    }

    fn ignore_ambiguity_in_sub_app<A: SystemSet, B: SystemSet>(
        self,
        app: &mut crate::SubApp,
        a: A,
        b: B,
    ) {
        app.inner.ignore_ambiguity(
            self.backend_label().backend(),
            BackendSystemSet(a),
            BackendSystemSet(b),
        );
    }

    fn remove_systems_in_set<S: SystemSet>(
        self,
        app: &mut App,
        set: S,
        policy: ScheduleCleanupPolicy,
    ) -> Result<usize, ScheduleEditError> {
        app.inner
            .remove_systems_in_set(
                self.backend_label().backend(),
                BackendSystemSet(set),
                policy.backend(),
            )
            .map_err(ScheduleEditError::from_backend)
    }

    fn remove_systems_in_set_from_sub_app<S: SystemSet>(
        self,
        app: &mut crate::SubApp,
        set: S,
        policy: ScheduleCleanupPolicy,
    ) -> Result<usize, ScheduleEditError> {
        app.inner
            .remove_systems_in_set(
                self.backend_label().backend(),
                BackendSystemSet(set),
                policy.backend(),
            )
            .map_err(ScheduleEditError::from_backend)
    }

    fn init_app(self, app: &mut App) {
        app.inner.init_schedule(self.backend_label().backend());
    }

    fn run_app(self, app: &mut App) {
        app.inner
            .world_mut()
            .run_schedule(self.backend_label().backend());
    }

    fn run_sub_app(self, app: &mut crate::SubApp) {
        app.inner
            .world_mut()
            .run_schedule(self.backend_label().backend());
    }

    fn set_executor_app(
        self,
        app: &mut App,
        executor: ScheduleExecutor,
    ) -> Result<(), ScheduleExecutorError> {
        if app
            .inner
            .get_schedule(self.backend_label().backend())
            .is_none()
        {
            return Err(ScheduleExecutorError::ScheduleNotFound);
        }
        executor.validate()?;
        app.inner
            .edit_schedule(self.backend_label().backend(), |schedule| {
                executor.apply(schedule)
            });
        Ok(())
    }

    fn set_executor_sub_app(
        self,
        app: &mut crate::SubApp,
        executor: ScheduleExecutor,
    ) -> Result<(), ScheduleExecutorError> {
        if app
            .inner
            .get_schedule(self.backend_label().backend())
            .is_none()
        {
            return Err(ScheduleExecutorError::ScheduleNotFound);
        }
        executor.validate()?;
        app.inner
            .edit_schedule(self.backend_label().backend(), |schedule| {
                executor.apply(schedule)
            });
        Ok(())
    }

    fn inspect_app(self, app: &App) -> Option<ScheduleInspection> {
        app.inner
            .get_schedule(self.backend_label().backend())
            .map(|schedule| ScheduleInspection::from_backend(schedule, app.inner.world()))
    }

    fn inspect_sub_app(self, app: &crate::SubApp) -> Option<ScheduleInspection> {
        app.inner
            .get_schedule(self.backend_label().backend())
            .map(|schedule| ScheduleInspection::from_backend(schedule, app.inner.world()))
    }
}

impl<L: usf_ecs::ScheduleLabel> ScheduleTarget for L {
    fn backend_label(self) -> ScheduleIdentity {
        use bevy_ecs::schedule::ScheduleLabel as _;
        ScheduleIdentity::new(BackendScheduleLabel(self).intern())
    }

    fn add_to_app<Marker, F: SystemFunction<Marker>>(self, app: &mut App, systems: F) {
        systems.register_label(app, self);
    }

    fn add_to_sub_app<Marker, F: SystemFunction<Marker>>(
        self,
        app: &mut crate::SubApp,
        systems: F,
    ) {
        systems.register_sub_app_label(app, self);
    }

    fn configure_app(self, app: &mut App, sets: SystemSetConfigs) {
        app.inner
            .configure_sets(BackendScheduleLabel(self), sets.inner);
    }

    fn configure_sub_app(self, app: &mut crate::SubApp, sets: SystemSetConfigs) {
        app.inner
            .configure_sets(BackendScheduleLabel(self), sets.inner);
    }

    fn ignore_ambiguity_in_app<A: SystemSet, B: SystemSet>(self, app: &mut App, a: A, b: B) {
        app.inner.ignore_ambiguity(
            BackendScheduleLabel(self),
            BackendSystemSet(a),
            BackendSystemSet(b),
        );
    }

    fn ignore_ambiguity_in_sub_app<A: SystemSet, B: SystemSet>(
        self,
        app: &mut crate::SubApp,
        a: A,
        b: B,
    ) {
        app.inner.ignore_ambiguity(
            BackendScheduleLabel(self),
            BackendSystemSet(a),
            BackendSystemSet(b),
        );
    }

    fn remove_systems_in_set<S: SystemSet>(
        self,
        app: &mut App,
        set: S,
        policy: ScheduleCleanupPolicy,
    ) -> Result<usize, ScheduleEditError> {
        app.inner
            .remove_systems_in_set(
                BackendScheduleLabel(self),
                BackendSystemSet(set),
                policy.backend(),
            )
            .map_err(ScheduleEditError::from_backend)
    }

    fn remove_systems_in_set_from_sub_app<S: SystemSet>(
        self,
        app: &mut crate::SubApp,
        set: S,
        policy: ScheduleCleanupPolicy,
    ) -> Result<usize, ScheduleEditError> {
        app.inner
            .remove_systems_in_set(
                BackendScheduleLabel(self),
                BackendSystemSet(set),
                policy.backend(),
            )
            .map_err(ScheduleEditError::from_backend)
    }

    fn init_app(self, app: &mut App) {
        app.inner.init_schedule(BackendScheduleLabel(self));
    }

    fn run_app(self, app: &mut App) {
        app.inner
            .world_mut()
            .run_schedule(BackendScheduleLabel(self));
    }

    fn run_sub_app(self, app: &mut crate::SubApp) {
        app.inner
            .world_mut()
            .run_schedule(BackendScheduleLabel(self));
    }

    fn set_executor_app(
        self,
        app: &mut App,
        executor: ScheduleExecutor,
    ) -> Result<(), ScheduleExecutorError> {
        if app
            .inner
            .get_schedule(BackendScheduleLabel(self.clone()))
            .is_none()
        {
            return Err(ScheduleExecutorError::ScheduleNotFound);
        }
        executor.validate()?;
        app.inner
            .edit_schedule(BackendScheduleLabel(self), |schedule| {
                executor.apply(schedule)
            });
        Ok(())
    }

    fn set_executor_sub_app(
        self,
        app: &mut crate::SubApp,
        executor: ScheduleExecutor,
    ) -> Result<(), ScheduleExecutorError> {
        if app
            .inner
            .get_schedule(BackendScheduleLabel(self.clone()))
            .is_none()
        {
            return Err(ScheduleExecutorError::ScheduleNotFound);
        }
        executor.validate()?;
        app.inner
            .edit_schedule(BackendScheduleLabel(self), |schedule| {
                executor.apply(schedule)
            });
        Ok(())
    }

    fn inspect_app(self, app: &App) -> Option<ScheduleInspection> {
        app.inner
            .get_schedule(BackendScheduleLabel(self))
            .map(|schedule| ScheduleInspection::from_backend(schedule, app.inner.world()))
    }

    fn inspect_sub_app(self, app: &crate::SubApp) -> Option<ScheduleInspection> {
        app.inner
            .get_schedule(BackendScheduleLabel(self))
            .map(|schedule| ScheduleInspection::from_backend(schedule, app.inner.world()))
    }
}

/// A system or group of systems with fluent USF scheduling configuration.
#[must_use]
pub struct SystemConfigs {
    pub(crate) inner: bevy_ecs::schedule::ScheduleConfigs<bevy_ecs::system::ScheduleSystem>,
}

/// A system-set configuration ready to register in a schedule.
#[must_use]
pub struct SystemSetConfigs {
    pub(crate) inner: bevy_ecs::schedule::ScheduleConfigs<bevy_ecs::schedule::InternedSystemSet>,
}

/// Compose ordering and run conditions on authored system-set labels.
pub trait IntoSystemSetConfigs: Sized {
    #[doc(hidden)]
    fn into_usf_set_configs(self) -> SystemSetConfigs;

    fn before<S: SystemSet>(self, set: S) -> SystemSetConfigs {
        self.into_usf_set_configs().before(set)
    }

    fn after<S: SystemSet>(self, set: S) -> SystemSetConfigs {
        self.into_usf_set_configs().after(set)
    }

    fn before_ignore_deferred<S: SystemSet>(self, set: S) -> SystemSetConfigs {
        self.into_usf_set_configs().before_ignore_deferred(set)
    }

    fn after_ignore_deferred<S: SystemSet>(self, set: S) -> SystemSetConfigs {
        self.into_usf_set_configs().after_ignore_deferred(set)
    }

    fn before_weak<S: SystemSet>(self, set: S) -> SystemSetConfigs {
        self.into_usf_set_configs().before_weak(set)
    }

    fn after_weak<S: SystemSet>(self, set: S) -> SystemSetConfigs {
        self.into_usf_set_configs().after_weak(set)
    }

    fn ambiguous_with<S: SystemSet>(self, set: S) -> SystemSetConfigs {
        self.into_usf_set_configs().ambiguous_with(set)
    }

    fn ambiguous_with_all(self) -> SystemSetConfigs {
        self.into_usf_set_configs().ambiguous_with_all()
    }

    fn run_if<C, Marker>(self, condition: C) -> SystemSetConfigs
    where
        C: usf_ecs::IntoSystem<(), bool, Marker>,
        C::System: usf_ecs::ReadOnlySystem,
    {
        self.into_usf_set_configs().run_if(condition)
    }

    fn distributive_run_if<C, Marker>(self, condition: C) -> SystemSetConfigs
    where
        C: usf_ecs::IntoSystem<(), bool, Marker> + Clone,
        C::System: usf_ecs::ReadOnlySystem,
    {
        self.into_usf_set_configs().distributive_run_if(condition)
    }
}

impl<S: SystemSet> IntoSystemSetConfigs for S {
    fn into_usf_set_configs(self) -> SystemSetConfigs {
        SystemSetConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::into_configs(BackendSystemSet(self)),
        }
    }
}

impl IntoSystemSetConfigs for SystemSetConfigs {
    fn into_usf_set_configs(self) -> SystemSetConfigs {
        self
    }
}

impl SystemSetConfigs {
    pub fn before<S: SystemSet>(self, set: S) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::before(
                self.inner,
                BackendSystemSet(set),
            ),
        }
    }

    pub fn after<S: SystemSet>(self, set: S) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::after(
                self.inner,
                BackendSystemSet(set),
            ),
        }
    }

    pub fn before_ignore_deferred<S: SystemSet>(self, set: S) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::before_ignore_deferred(
                self.inner,
                BackendSystemSet(set),
            ),
        }
    }

    pub fn after_ignore_deferred<S: SystemSet>(self, set: S) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::after_ignore_deferred(
                self.inner,
                BackendSystemSet(set),
            ),
        }
    }

    pub fn before_weak<S: SystemSet>(self, set: S) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::before_weak(
                self.inner,
                BackendSystemSet(set),
            ),
        }
    }

    pub fn after_weak<S: SystemSet>(self, set: S) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::after_weak(
                self.inner,
                BackendSystemSet(set),
            ),
        }
    }

    pub fn ambiguous_with<S: SystemSet>(self, set: S) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::ambiguous_with(
                self.inner,
                BackendSystemSet(set),
            ),
        }
    }

    pub fn ambiguous_with_all(self) -> Self {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::ambiguous_with_all(self.inner),
        }
    }

    pub fn run_if<C, Marker>(self, condition: C) -> Self
    where
        C: usf_ecs::IntoSystem<(), bool, Marker>,
        C::System: usf_ecs::ReadOnlySystem,
    {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::run_if(self.inner, condition),
        }
    }

    pub fn distributive_run_if<C, Marker>(self, condition: C) -> Self
    where
        C: usf_ecs::IntoSystem<(), bool, Marker> + Clone,
        C::System: usf_ecs::ReadOnlySystem,
    {
        Self {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::distributive_run_if(
                self.inner, condition,
            ),
        }
    }
}

/// Bevy-shaped scheduling composition using USF schedule and set labels.
/// Import this trait from `usf_app::prelude` for `.chain()`, `.in_set()`,
/// ordering, and run-condition methods.
pub trait IntoSystemConfigs<Marker>: Sized {
    #[doc(hidden)]
    fn into_usf_configs(self) -> SystemConfigs;

    fn chain(self) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::chain(self.into_usf_configs().inner),
        }
    }
    fn chain_ignore_deferred(self) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::chain_ignore_deferred(
                self.into_usf_configs().inner,
            ),
        }
    }
    fn chain_weak(self) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::chain_weak(
                self.into_usf_configs().inner,
            ),
        }
    }
    fn in_set<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::in_set(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn before<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::before(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn before_ignore_deferred<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::before_ignore_deferred(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn after_ignore_deferred<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::after_ignore_deferred(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn before_weak<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::before_weak(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn after_weak<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::after_weak(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn after<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::after(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn ambiguous_with<S: SystemSet>(self, set: S) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::ambiguous_with(
                self.into_usf_configs().inner,
                BackendSystemSet(set),
            ),
        }
    }
    fn ambiguous_with_all(self) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::ambiguous_with_all(
                self.into_usf_configs().inner,
            ),
        }
    }
    fn run_if<C, ConditionMarker>(self, condition: C) -> SystemConfigs
    where
        C: usf_ecs::IntoSystem<(), bool, ConditionMarker>,
        C::System: usf_ecs::ReadOnlySystem,
    {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::run_if(
                self.into_usf_configs().inner,
                condition,
            ),
        }
    }
    fn distributive_run_if<C, ConditionMarker>(self, condition: C) -> SystemConfigs
    where
        C: usf_ecs::IntoSystem<(), bool, ConditionMarker> + Clone,
        C::System: usf_ecs::ReadOnlySystem,
    {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::distributive_run_if(
                self.into_usf_configs().inner,
                condition,
            ),
        }
    }
}

impl<F, Marker> IntoSystemConfigs<Marker> for F
where
    F: bevy_ecs::schedule::IntoScheduleConfigs<bevy_ecs::system::ScheduleSystem, Marker>,
{
    fn into_usf_configs(self) -> SystemConfigs {
        SystemConfigs {
            inner: bevy_ecs::schedule::IntoScheduleConfigs::into_configs(self),
        }
    }
}

impl IntoSystemConfigs<()> for SystemConfigs {
    fn into_usf_configs(self) -> SystemConfigs {
        self
    }
}

impl SystemFunction<()> for SystemConfigs {
    fn register(self, app: &mut App, schedule: BuiltInSchedule) {
        app.add_backend_systems(schedule, self.inner);
    }
    fn register_label<L: usf_ecs::ScheduleLabel>(self, app: &mut App, schedule: L) {
        app.inner
            .add_systems(BackendScheduleLabel(schedule), self.inner);
    }
    fn register_sub_app_label<L: usf_ecs::ScheduleLabel>(
        self,
        app: &mut crate::SubApp,
        schedule: L,
    ) {
        app.inner
            .add_systems(BackendScheduleLabel(schedule), self.inner);
    }
    fn register_sub_app_schedule(self, app: &mut crate::SubApp, schedule: BuiltInSchedule) {
        app.inner
            .add_systems(schedule.backend_label().backend(), self.inner);
    }
}

impl<S, Marker> SystemFunction<Marker> for S
where
    S: bevy_ecs::schedule::IntoScheduleConfigs<bevy_ecs::system::ScheduleSystem, Marker>,
{
    fn register(self, app: &mut App, schedule: BuiltInSchedule) {
        app.add_backend_systems(schedule, self);
    }
    fn register_label<L: usf_ecs::ScheduleLabel>(self, app: &mut App, schedule: L) {
        app.inner.add_systems(BackendScheduleLabel(schedule), self);
    }
    fn register_sub_app_label<L: usf_ecs::ScheduleLabel>(
        self,
        app: &mut crate::SubApp,
        schedule: L,
    ) {
        app.inner.add_systems(BackendScheduleLabel(schedule), self);
    }
    fn register_sub_app_schedule(self, app: &mut crate::SubApp, schedule: BuiltInSchedule) {
        app.inner
            .add_systems(schedule.backend_label().backend(), self);
    }
}
