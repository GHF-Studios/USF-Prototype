use crate::{
    IntoSystemSetConfigs, ScheduleExecutor, ScheduleExecutorError, ScheduleTarget, SystemFunction,
};
use bevy_ecs::schedule::ScheduleLabel as _;
use usf_ecs::{
    BackendScheduleLabel, BackendWorldExt, Disabled, ScheduleLabel, TableStorage, WorldMut,
    WorldRef,
};

/// Stable identity used to look up a sub-application. Derive this for a
/// unit struct to get a type-scoped label, or pass a string label directly.
pub trait AppLabel {
    fn app_label_key(&self) -> String;
}

impl AppLabel for String {
    fn app_label_key(&self) -> String {
        format!("string:{self}")
    }
}

impl AppLabel for &str {
    fn app_label_key(&self) -> String {
        format!("string:{self}")
    }
}

impl AppLabel for &String {
    fn app_label_key(&self) -> String {
        format!("string:{self}")
    }
}

/// A separately scheduled world attached to a parent [`crate::App`].
pub struct SubApp {
    pub(crate) inner: bevy_app::SubApp,
}

impl SubApp {
    pub fn new() -> Self {
        let mut inner = bevy_app::SubApp::new();
        inner
            .world_mut()
            .usf_view_mut()
            .register_disabling_component::<Disabled, TableStorage>();
        Self { inner }
    }

    pub fn world(&self) -> WorldRef<'_> {
        self.inner.world().usf_view()
    }
    pub fn world_mut(&mut self) -> WorldMut<'_> {
        self.inner.world_mut().usf_view_mut()
    }

    /// Add or replace a custom schedule constructed from an authored label.
    pub fn add_schedule(&mut self, schedule: crate::Schedule) -> &mut Self {
        self.inner.add_schedule(schedule.into_backend());
        self
    }

    pub fn insert_resource<T: Send + Sync + 'static>(&mut self, resource: T) -> &mut Self {
        self.world_mut().insert_resource(resource);
        self
    }

    pub fn init_resource<T: Default + Send + Sync + 'static>(&mut self) -> &mut Self {
        self.world_mut().init_resource::<T>();
        self
    }

    pub fn init_resource_with<T: Send + Sync + 'static>(
        &mut self,
        initialize: impl FnOnce(&mut WorldMut<'_>) -> T,
    ) -> &mut Self {
        self.world_mut().init_resource_with(initialize);
        self
    }

    pub fn insert_local_resource<T: 'static>(&mut self, resource: T) -> &mut Self {
        self.world_mut().insert_local_resource(resource);
        self
    }

    pub fn init_local_resource<T: Default + 'static>(&mut self) -> &mut Self {
        self.world_mut().init_local_resource::<T>();
        self
    }

    pub fn init_local_resource_with<T: 'static>(
        &mut self,
        initialize: impl FnOnce(&mut WorldMut<'_>) -> T,
    ) -> &mut Self {
        self.world_mut().init_local_resource_with(initialize);
        self
    }

    /// Register a component payload that is inserted whenever another payload
    /// is added. Do this before the requiring component is used in the world.
    pub fn register_required_components<T, R>(&mut self) -> &mut Self
    where
        T: usf_ecs::ComponentType,
        R: usf_ecs::ComponentType + Default,
    {
        self.world_mut().register_required_components::<T, R>();
        self
    }

    /// Register a required payload using a content-authored constructor.
    pub fn register_required_components_with<T, R>(
        &mut self,
        constructor: impl Fn() -> R + 'static,
    ) -> &mut Self
    where
        T: usf_ecs::ComponentType,
        R: usf_ecs::ComponentType,
    {
        self.world_mut()
            .register_required_components_with::<T, R>(constructor);
        self
    }

    /// Choose the schedule run by this sub-app during its parent's update.
    pub fn set_update_schedule<L: ScheduleLabel>(&mut self, label: L) {
        self.inner.update_schedule = Some(BackendScheduleLabel(label).intern());
    }

    /// Configure extraction from the parent app's main world before this
    /// sub-app's update schedule runs. The source is read-only and the target
    /// is the sub-app's mutable world.
    pub fn set_extract<F>(&mut self, mut extract: F) -> &mut Self
    where
        F: FnMut(WorldRef<'_>, &mut WorldMut<'_>) + Send + 'static,
    {
        self.inner.set_extract(move |source, target| {
            extract(source.usf_view(), &mut target.usf_view_mut());
        });
        self
    }

    /// Run an authored extraction callback before the callback already
    /// configured for this sub-app, preserving that callback.
    pub fn add_extract_before<F>(&mut self, extract: F) -> &mut Self
    where
        F: FnMut(WorldRef<'_>, &mut WorldMut<'_>) + Send + 'static,
    {
        chain_extract(&mut self.inner, extract, true);
        self
    }

    /// Run an authored extraction callback after the callback already
    /// configured for this sub-app, preserving that callback.
    pub fn add_extract_after<F>(&mut self, extract: F) -> &mut Self
    where
        F: FnMut(WorldRef<'_>, &mut WorldMut<'_>) + Send + 'static,
    {
        chain_extract(&mut self.inner, extract, false);
        self
    }

    /// Configure build diagnostics and deferred synchronization for schedules
    /// currently present in this sub-app. Schedules created later use their
    /// own defaults.
    pub fn configure_schedules(&mut self, settings: usf_ecs::ScheduleBuildSettings) -> &mut Self {
        self.inner
            .configure_schedules(crate::schedule::backend_build_settings(settings));
        self
    }

    /// Exclude an authored component payload from schedule ambiguity reports.
    pub fn allow_ambiguous_component<T: usf_ecs::ComponentType, S: usf_ecs::Storage>(
        &mut self,
    ) -> &mut Self {
        self.inner
            .allow_ambiguous_component::<usf_ecs::Component<T, S>>();
        self
    }

    /// Exclude an authored resource payload from schedule ambiguity reports.
    pub fn allow_ambiguous_resource<T: Send + Sync + 'static>(&mut self) -> &mut Self {
        self.inner
            .allow_ambiguous_resource::<usf_ecs::Resource<T>>();
        self
    }

    /// Declare two system sets intentionally ambiguous in the selected schedule.
    pub fn ignore_ambiguity<L: ScheduleTarget, A: usf_ecs::SystemSet, B: usf_ecs::SystemSet>(
        &mut self,
        schedule: L,
        a: A,
        b: B,
    ) -> &mut Self {
        schedule.ignore_ambiguity_in_sub_app(self, a, b);
        self
    }

    /// Register a required payload with explicit storage choices for both types.
    pub fn register_required_components_with_storage<T, TS, R, RS>(
        &mut self,
        constructor: impl Fn() -> R + 'static,
    ) -> &mut Self
    where
        T: usf_ecs::ComponentType,
        TS: usf_ecs::Storage,
        R: usf_ecs::ComponentType,
        RS: usf_ecs::Storage,
    {
        self.world_mut()
            .register_required_components_with_storage::<T, TS, R, RS>(constructor);
        self
    }

    /// Run the configured update schedule once and clear change-detection
    /// trackers. This bypasses the parent app's extraction/update traversal.
    pub fn update(&mut self) {
        self.inner.update();
    }

    /// Run this schedule directly once, outside the parent's update traversal.
    /// Calling this with `FixedUpdate` runs it exactly once and bypasses the
    /// fixed-update accumulator and loop.
    pub fn run_schedule<L: ScheduleTarget>(&mut self, label: L) {
        label.run_sub_app(self);
    }

    /// Inspect a schedule already present in this sub-app without initializing
    /// or rebuilding it.
    pub fn inspect_schedule<L: ScheduleTarget>(
        &self,
        label: L,
    ) -> Option<crate::ScheduleInspection> {
        label.inspect_sub_app(self)
    }

    /// Set the executor for a schedule already present in this sub-app.
    ///
    /// Selecting a multi-threaded executor returns an error when this crate
    /// was built without its `multi_threaded` feature.
    pub fn set_schedule_executor<L: ScheduleTarget>(
        &mut self,
        label: L,
        executor: ScheduleExecutor,
    ) -> Result<&mut Self, ScheduleExecutorError> {
        label.set_executor_sub_app(self, executor)?;
        Ok(self)
    }

    /// Add systems to an authored sub-app schedule.
    pub fn add_systems<L: ScheduleTarget, F, M>(&mut self, label: L, systems: F)
    where
        F: SystemFunction<M>,
    {
        label.add_to_sub_app(self, systems);
    }

    /// Register a system in the sub-app's world for later push-driven execution.
    pub fn register_system<I, O, M>(
        &mut self,
        system: impl usf_ecs::IntoSystem<I, O, M> + 'static,
    ) -> usf_ecs::SystemId<I, O>
    where
        I: usf_ecs::SystemInput + usf_ecs::__private::SystemInput + 'static,
        for<'i> I:
            usf_ecs::__private::SystemInput<Inner<'i> = <I as usf_ecs::SystemInput>::Inner<'i>>,
        O: 'static,
    {
        self.world_mut().register_system(system)
    }

    /// Register a system with a strong handle that queues cleanup after the
    /// last handle clone is dropped.
    pub fn register_tracked_system<I, O, M>(
        &mut self,
        system: impl usf_ecs::IntoSystem<I, O, M> + 'static,
    ) -> usf_ecs::SystemHandle<I, O>
    where
        I: usf_ecs::SystemInput + usf_ecs::__private::SystemInput + 'static,
        for<'i> I:
            usf_ecs::__private::SystemInput<Inner<'i> = <I as usf_ecs::SystemInput>::Inner<'i>>,
        O: 'static,
    {
        self.world_mut().register_tracked_system(system)
    }

    pub fn configure_sets<L: ScheduleTarget>(
        &mut self,
        schedule: L,
        sets: impl IntoSystemSetConfigs,
    ) {
        schedule.configure_sub_app(self, sets.into_usf_set_configs());
    }

    /// Remove systems belonging to a configured set in the selected schedule.
    /// The backend may rebuild the schedule immediately to preserve its graph
    /// invariants; use an `AllowBreakages` policy only when that is intended.
    pub fn remove_systems_in_set<L: ScheduleTarget, S: usf_ecs::SystemSet>(
        &mut self,
        schedule: L,
        set: S,
        policy: crate::ScheduleCleanupPolicy,
    ) -> Result<usize, crate::ScheduleEditError> {
        schedule.remove_systems_in_set_from_sub_app(self, set, policy)
    }
}

/// Mutable USF API view of a sub-app already owned by an [`crate::App`].
///
/// The view borrows the installed sub-app and cannot outlive or remove it.
pub struct SubAppMut<'a> {
    inner: &'a mut bevy_app::SubApp,
}

impl<'a> SubAppMut<'a> {
    pub(crate) fn new(inner: &'a mut bevy_app::SubApp) -> Self {
        Self { inner }
    }

    pub fn world(&self) -> WorldRef<'_> {
        self.inner.world().usf_view()
    }

    pub fn world_mut(&mut self) -> WorldMut<'_> {
        self.inner.world_mut().usf_view_mut()
    }

    pub fn add_schedule(&mut self, schedule: crate::Schedule) -> &mut Self {
        self.inner.add_schedule(schedule.into_backend());
        self
    }

    pub fn add_systems<L: ScheduleTarget, M>(
        &mut self,
        schedule: L,
        systems: impl crate::IntoSystemConfigs<M>,
    ) -> &mut Self {
        self.inner.add_systems(
            schedule.backend_label().backend(),
            systems.into_usf_configs().inner,
        );
        self
    }

    pub fn configure_sets<L: ScheduleTarget>(
        &mut self,
        schedule: L,
        sets: impl IntoSystemSetConfigs,
    ) -> &mut Self {
        self.inner.configure_sets(
            schedule.backend_label().backend(),
            sets.into_usf_set_configs().inner,
        );
        self
    }

    pub fn set_update_schedule<L: ScheduleTarget>(&mut self, schedule: L) -> &mut Self {
        self.inner.update_schedule = Some(schedule.backend_label().backend());
        self
    }

    pub fn set_extract<F>(&mut self, mut extract: F) -> &mut Self
    where
        F: FnMut(WorldRef<'_>, &mut WorldMut<'_>) + Send + 'static,
    {
        self.inner.set_extract(move |source, target| {
            extract(source.usf_view(), &mut target.usf_view_mut());
        });
        self
    }

    /// Run an authored extraction callback before the callback already
    /// configured for this sub-app, preserving that callback.
    pub fn add_extract_before<F>(&mut self, extract: F) -> &mut Self
    where
        F: FnMut(WorldRef<'_>, &mut WorldMut<'_>) + Send + 'static,
    {
        chain_extract(self.inner, extract, true);
        self
    }

    /// Run an authored extraction callback after the callback already
    /// configured for this sub-app, preserving that callback.
    pub fn add_extract_after<F>(&mut self, extract: F) -> &mut Self
    where
        F: FnMut(WorldRef<'_>, &mut WorldMut<'_>) + Send + 'static,
    {
        chain_extract(self.inner, extract, false);
        self
    }

    pub fn configure_schedules(&mut self, settings: usf_ecs::ScheduleBuildSettings) -> &mut Self {
        self.inner
            .configure_schedules(crate::schedule::backend_build_settings(settings));
        self
    }

    pub fn allow_ambiguous_component<T: usf_ecs::ComponentType, S: usf_ecs::Storage>(
        &mut self,
    ) -> &mut Self {
        self.inner
            .allow_ambiguous_component::<usf_ecs::Component<T, S>>();
        self
    }

    pub fn allow_ambiguous_resource<T: Send + Sync + 'static>(&mut self) -> &mut Self {
        self.inner
            .allow_ambiguous_resource::<usf_ecs::Resource<T>>();
        self
    }

    pub fn ignore_ambiguity<L: ScheduleTarget, A: usf_ecs::SystemSet, B: usf_ecs::SystemSet>(
        &mut self,
        schedule: L,
        a: A,
        b: B,
    ) -> &mut Self {
        self.inner.ignore_ambiguity(
            schedule.backend_label().backend(),
            usf_ecs::BackendSystemSet(a),
            usf_ecs::BackendSystemSet(b),
        );
        self
    }

    pub fn insert_resource<T: Send + Sync + 'static>(&mut self, value: T) -> &mut Self {
        self.world_mut().insert_resource(value);
        self
    }

    pub fn init_resource<T: Default + Send + Sync + 'static>(&mut self) -> &mut Self {
        self.world_mut().init_resource::<T>();
        self
    }

    pub fn run_schedule<L: ScheduleTarget>(&mut self, schedule: L) {
        self.inner
            .world_mut()
            .run_schedule(schedule.backend_label().backend());
    }

    pub fn inspect_schedule<L: ScheduleTarget>(
        &self,
        schedule: L,
    ) -> Option<crate::ScheduleInspection> {
        self.inner
            .get_schedule(schedule.backend_label().backend())
            .map(|schedule| crate::ScheduleInspection::from_backend(schedule, self.inner.world()))
    }

    pub fn set_schedule_executor<L: ScheduleTarget>(
        &mut self,
        schedule: L,
        executor: ScheduleExecutor,
    ) -> Result<&mut Self, ScheduleExecutorError> {
        let label = schedule.backend_label().backend();
        if self.inner.get_schedule(label).is_none() {
            return Err(ScheduleExecutorError::ScheduleNotFound);
        }
        executor.validate()?;
        self.inner
            .edit_schedule(label, |schedule| executor.apply(schedule));
        Ok(self)
    }

    pub fn remove_systems_in_set<L: ScheduleTarget, S: usf_ecs::SystemSet>(
        &mut self,
        schedule: L,
        set: S,
        policy: crate::ScheduleCleanupPolicy,
    ) -> Result<usize, crate::ScheduleEditError> {
        self.inner
            .remove_systems_in_set(
                schedule.backend_label().backend(),
                usf_ecs::BackendSystemSet(set),
                policy.backend(),
            )
            .map_err(crate::ScheduleEditError::from_backend)
    }

    pub fn update(&mut self) {
        self.inner.update();
    }
}

impl Default for SubApp {
    fn default() -> Self {
        Self::new()
    }
}

fn chain_extract<F>(sub_app: &mut bevy_app::SubApp, mut extract: F, before_existing: bool)
where
    F: FnMut(WorldRef<'_>, &mut WorldMut<'_>) + Send + 'static,
{
    let mut existing = sub_app.take_extract();
    sub_app.set_extract(move |source, target| {
        if before_existing {
            extract(source.usf_view(), &mut target.usf_view_mut());
        }
        if let Some(existing) = existing.as_mut() {
            existing(source, target);
        }
        if !before_existing {
            extract(source.usf_view(), &mut target.usf_view_mut());
        }
    });
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, bevy_app::AppLabel)]
pub(crate) struct NamedSubApp(String);

impl NamedSubApp {
    pub(crate) fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }
}
