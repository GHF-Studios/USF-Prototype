use std::sync::Arc;
use usf_ecs::{BackendWorldExt, Message};

use crate::sub_app::NamedSubApp;
use crate::{
    AppExit, AppLabel, BuiltInSchedule, ErrorPolicy, IntoSystemSetConfigs, Plugin, Schedule,
    ScheduleExecutor, ScheduleExecutorError, ScheduleTarget, SubApp, SystemFunction,
};

/// Observable lifecycle state for the USF-authored plugin set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLifecycleState {
    /// At least one plugin has not reported readiness yet.
    Waiting,
    /// Every added plugin is ready, but `finish` has not run.
    Ready,
    /// Plugin finish callbacks have completed.
    Finished,
    /// Plugin cleanup callbacks have completed.
    Cleaned,
}

/// Application host for USF ECS content. Backend app and world types stay
/// private; content composes plugins, systems, and USF ECS types here.
pub struct App {
    pub(crate) inner: bevy_app::App,
    plugins: Vec<Arc<dyn Plugin>>,
    building_plugins: Vec<core::any::TypeId>,
    finished_plugins: bool,
    cleaned_plugins: bool,
    cleanup_on_drop: bool,
    runner: Option<Box<dyn FnOnce(App) -> AppExit>>,
    error_policy: Option<ErrorPolicy>,
}

impl App {
    pub(crate) fn add_backend_systems<M>(
        &mut self,
        schedule: BuiltInSchedule,
        systems: impl bevy_ecs::schedule::IntoScheduleConfigs<bevy_ecs::system::ScheduleSystem, M>,
    ) {
        self.inner
            .add_systems(schedule.backend_label().backend(), systems);
    }

    /// Create an app with the standard main schedule and lifecycle resources.
    pub fn new() -> Self {
        Self::from_backend(bevy_app::App::new())
    }

    /// Create an app with an empty world and no default schedules.
    pub fn empty() -> Self {
        Self::from_backend(bevy_app::App::empty())
    }

    /// Add or replace a custom schedule constructed from an authored label.
    pub fn add_schedule(&mut self, schedule: Schedule) -> &mut Self {
        self.inner.add_schedule(schedule.into_backend());
        self
    }

    fn from_backend(mut inner: bevy_app::App) -> Self {
        inner
            .world_mut()
            .usf_view_mut()
            .register_disabling_component::<usf_ecs::Disabled, usf_ecs::TableStorage>();
        Self {
            inner,
            plugins: Vec::new(),
            building_plugins: Vec::new(),
            finished_plugins: false,
            cleaned_plugins: false,
            cleanup_on_drop: false,
            runner: None,
            error_policy: None,
        }
    }

    pub fn add_plugin<P: Plugin>(&mut self, plugin: P) -> &mut Self {
        assert!(
            !self.finished_plugins,
            "plugins cannot be added after app setup is finished"
        );
        let plugin_type = plugin.plugin_type_id();
        let already_added = self
            .plugins
            .iter()
            .any(|added| added.plugin_type_id() == plugin_type);
        if plugin.is_unique() && already_added {
            panic!("plugin `{}` may only be added once", plugin.name());
        }
        if self.building_plugins.contains(&plugin_type) {
            panic!(
                "plugin `{}` cannot be added recursively while building",
                plugin.name()
            );
        }
        // Mark before calling user plugin code: `build` can add dependencies,
        // including a cycle back to this plugin. The in-progress mark is part
        // of the app's registration state until `build` returns.
        self.building_plugins.push(plugin_type);
        plugin.build(self);
        let removed = self.building_plugins.pop();
        debug_assert_eq!(removed, Some(plugin_type));
        self.plugins.push(Arc::new(plugin));
        self
    }

    pub fn add_plugins<M>(&mut self, plugins: impl crate::Plugins<M>) -> &mut Self {
        crate::plugin::private::Plugins::add_to_app(plugins, self);
        self
    }

    /// Returns whether a plugin of type `P` has been added to this app.
    ///
    /// This checks the USF plugin set and does not expose backend plugin
    /// registry details.
    pub fn is_plugin_added<P: Plugin>(&self) -> bool {
        let expected = core::any::TypeId::of::<P>();
        self.plugins
            .iter()
            .any(|plugin| plugin.plugin_type_id() == expected)
            || self.building_plugins.contains(&expected)
    }

    pub fn add_systems<L: ScheduleTarget, M>(
        &mut self,
        schedule: L,
        systems: impl SystemFunction<M>,
    ) -> &mut Self {
        schedule.add_to_app(self, systems);
        self
    }

    /// Register a system in the app's world for later push-driven execution.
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

    /// Configure build diagnostics and deferred synchronization for schedules
    /// currently present in this app. Schedules created later use their own
    /// defaults.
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
        schedule.ignore_ambiguity_in_app(self, a, b);
        self
    }

    pub fn init_schedule<L: ScheduleTarget>(&mut self, label: L) -> &mut Self {
        label.init_app(self);
        self
    }

    /// Run this schedule directly once, outside the app's main schedule flow.
    /// Calling this with `FixedUpdate` runs it exactly once and bypasses the
    /// fixed-update accumulator and loop.
    pub fn run_schedule<L: ScheduleTarget>(&mut self, label: L) {
        label.run_app(self);
    }

    /// Inspect a schedule already present in the app without initializing or
    /// rebuilding it. The snapshot reports the current system count and, once
    /// initialized, the backend's executable system order.
    pub fn inspect_schedule<L: ScheduleTarget>(
        &self,
        label: L,
    ) -> Option<crate::ScheduleInspection> {
        label.inspect_app(self)
    }

    /// Set the executor for a schedule already present in this app.
    ///
    /// Selecting a multi-threaded executor returns an error when this crate
    /// was built without its `multi_threaded` feature.
    pub fn set_schedule_executor<L: ScheduleTarget>(
        &mut self,
        label: L,
        executor: ScheduleExecutor,
    ) -> Result<&mut Self, ScheduleExecutorError> {
        label.set_executor_app(self, executor)?;
        Ok(self)
    }

    /// Configure authored system-set labels in a built-in or custom schedule.
    pub fn configure_sets<L: ScheduleTarget>(
        &mut self,
        schedule: L,
        sets: impl IntoSystemSetConfigs,
    ) -> &mut Self {
        schedule.configure_app(self, sets.into_usf_set_configs());
        self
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
        schedule.remove_systems_in_set(self, set, policy)
    }

    pub fn add_message<T: Send + Sync + 'static>(&mut self) -> &mut Self {
        self.inner.add_message::<Message<T>>();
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

    /// Insert or replace a thread-safe resource value.
    pub fn insert_resource<T: Send + Sync + 'static>(&mut self, resource: T) -> &mut Self {
        self.world_mut().insert_resource(resource);
        self
    }

    /// Initialize a default resource only when it is absent.
    pub fn init_resource<T: Default + Send + Sync + 'static>(&mut self) -> &mut Self {
        self.world_mut().init_resource::<T>();
        self
    }

    /// Initialize a resource from the current world only when absent.
    pub fn init_resource_with<T: Send + Sync + 'static>(
        &mut self,
        initialize: impl FnOnce(&mut usf_ecs::WorldMut<'_>) -> T,
    ) -> &mut Self {
        self.world_mut().init_resource_with(initialize);
        self
    }

    /// Insert or replace a thread-affine local resource value.
    pub fn insert_local_resource<T: 'static>(&mut self, resource: T) -> &mut Self {
        self.world_mut().insert_local_resource(resource);
        self
    }

    /// Initialize a default thread-affine local resource only when absent.
    pub fn init_local_resource<T: Default + 'static>(&mut self) -> &mut Self {
        self.world_mut().init_local_resource::<T>();
        self
    }

    /// Initialize a local resource from the current world only when absent.
    pub fn init_local_resource_with<T: 'static>(
        &mut self,
        initialize: impl FnOnce(&mut usf_ecs::WorldMut<'_>) -> T,
    ) -> &mut Self {
        self.world_mut().init_local_resource_with(initialize);
        self
    }

    pub fn world(&self) -> usf_ecs::WorldRef<'_> {
        self.inner.world().usf_view()
    }
    pub fn world_mut(&mut self) -> usf_ecs::WorldMut<'_> {
        self.inner.world_mut().usf_view_mut()
    }

    /// Run the app's configured main schedule once. Its fixed-update loop may
    /// execute `FixedUpdate` zero, one, or several times according to elapsed
    /// time; this method does not mean one fixed simulation step.
    pub fn update(&mut self) {
        assert!(
            self.finish(),
            "app plugins are not ready; finish setup before updating"
        );
        self.inner.update();
    }

    /// Run one main schedule when plugins are ready, returning whether it ran.
    /// The fixed-update loop inside it may execute `FixedUpdate` zero or more
    /// times according to elapsed time.
    pub fn try_update(&mut self) -> bool {
        if !self.finish() {
            return false;
        }
        self.inner.update();
        true
    }

    /// Run the app's configured runner until it returns an exit status.
    pub fn run(&mut self) -> AppExit {
        while !self.finish() {
            std::thread::yield_now();
        }
        let plugins = std::mem::take(&mut self.plugins);
        let runner = self.runner.take();
        let error_policy = self.error_policy;
        self.inner.set_runner(move |inner| {
            let mut app = App {
                inner,
                plugins,
                building_plugins: Vec::new(),
                finished_plugins: true,
                cleaned_plugins: false,
                cleanup_on_drop: true,
                runner: None,
                error_policy,
            };
            match runner {
                Some(runner) => runner(app).into(),
                None => {
                    app.update();
                    app.should_exit().unwrap_or_default().into()
                }
            }
        });
        self.inner.run().into()
    }

    /// Replace the app runner, for example to provide a window/event loop.
    pub fn set_runner(&mut self, runner: impl FnOnce(App) -> AppExit + 'static) -> &mut Self {
        self.runner = Some(Box::new(runner));
        self
    }

    /// Set a built-in error policy for systems, conditions, commands, and
    /// observers. It may be configured only once, matching the backend app.
    pub fn set_error_policy(&mut self, policy: ErrorPolicy) -> &mut Self {
        assert!(
            self.error_policy.is_none(),
            "set_error_policy called more than once"
        );
        self.inner.set_error_handler(policy.backend_handler());
        self.error_policy = Some(policy);
        self
    }

    /// Return the explicitly selected error policy, or `None` when the
    /// backend's default severity-based policy is active.
    pub fn error_policy(&self) -> Option<ErrorPolicy> {
        self.error_policy
    }

    /// Whether an exit request has been written to the app's message stream.
    pub fn should_exit(&self) -> Option<AppExit> {
        self.inner.should_exit().map(Into::into)
    }

    /// Request application shutdown. The status is observed by the runner via
    /// [`App::should_exit`].
    pub fn request_exit(&mut self, status: AppExit) {
        self.inner.add_message::<bevy_app::AppExit>();
        let exit: bevy_app::AppExit = status.into();
        self.inner.world_mut().write_message(exit);
    }

    /// Attach a separately scheduled world under a typed or string label.
    pub fn insert_sub_app(&mut self, label: impl AppLabel, sub_app: SubApp) -> &mut Self {
        self.inner
            .insert_sub_app(NamedSubApp::new(label.app_label_key()), sub_app.inner);
        self
    }

    pub fn remove_sub_app(&mut self, label: impl AppLabel) -> Option<SubApp> {
        self.inner
            .remove_sub_app(NamedSubApp::new(label.app_label_key()))
            .map(|inner| SubApp { inner })
    }

    pub fn update_sub_app(&mut self, label: impl AppLabel) -> bool {
        let label = NamedSubApp::new(label.app_label_key());
        if self.inner.get_sub_app(label.clone()).is_none() {
            return false;
        }
        self.inner.update_sub_app_by_label(label);
        true
    }

    /// Borrow an installed sub-app for schedule and world configuration.
    pub fn sub_app_mut(&mut self, label: impl AppLabel) -> Option<crate::SubAppMut<'_>> {
        self.inner
            .get_sub_app_mut(NamedSubApp::new(label.app_label_key()))
            .map(crate::SubAppMut::new)
    }

    pub fn sub_app_world(&self, label: impl AppLabel) -> Option<usf_ecs::WorldRef<'_>> {
        self.inner
            .get_sub_app(NamedSubApp::new(label.app_label_key()))
            .map(|sub_app| sub_app.world().usf_view())
    }

    pub fn sub_app_world_mut(&mut self, label: impl AppLabel) -> Option<usf_ecs::WorldMut<'_>> {
        self.inner
            .get_sub_app_mut(NamedSubApp::new(label.app_label_key()))
            .map(|sub_app| sub_app.world_mut().usf_view_mut())
    }

    /// Complete plugin setup after all plugins have been added.
    pub fn plugins_ready(&self) -> bool {
        self.plugins.iter().all(|plugin| plugin.ready(self))
    }

    /// Current readiness/finish/cleanup state for authored plugins.
    pub fn lifecycle_state(&self) -> AppLifecycleState {
        if self.cleaned_plugins {
            AppLifecycleState::Cleaned
        } else if self.finished_plugins {
            AppLifecycleState::Finished
        } else if self.plugins_ready() {
            AppLifecycleState::Ready
        } else {
            AppLifecycleState::Waiting
        }
    }

    /// Finish plugin setup once every plugin reports readiness. Returns false
    /// when asynchronous plugin setup is still in progress.
    pub fn finish(&mut self) -> bool {
        if self.finished_plugins {
            return true;
        }
        if !self.plugins_ready() {
            return false;
        }
        let mut index = 0;
        while index < self.plugins.len() {
            let plugin = Arc::clone(&self.plugins[index]);
            plugin.finish(self);
            index += 1;
        }
        self.inner.finish();
        self.finished_plugins = true;
        true
    }

    /// Run plugin cleanup after finish.
    pub fn cleanup(&mut self) {
        if self.cleaned_plugins {
            return;
        }
        if !self.finish() {
            return;
        }
        self.inner.cleanup();
        let mut index = 0;
        while index < self.plugins.len() {
            let plugin = Arc::clone(&self.plugins[index]);
            plugin.cleanup(self);
            index += 1;
        }
        self.cleaned_plugins = true;
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if self.cleanup_on_drop && !self.cleaned_plugins {
            self.cleanup();
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
