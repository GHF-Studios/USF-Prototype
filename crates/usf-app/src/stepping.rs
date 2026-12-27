use crate::ScheduleTarget;
use usf_ecs::IntoSystem;

/// Controls schedule-by-schedule and system-by-system execution stepping.
///
/// Insert this as a resource and mutate it through `ResMut<Stepping>`. The
/// `debug_stepping` feature must be enabled in `usf-app` for
/// [`enable`](Self::enable) to pause execution. Schedule and system behavior
/// changes take effect at the backend's next frame boundary. Built-in app
/// schedules and authored USF schedule labels use the same identity as
/// `App::add_systems`.
///
/// This wrapper intentionally exposes system-type controls, but not backend
/// schedule internals such as interned labels or graph node identifiers.
pub struct Stepping {
    inner: bevy_ecs::schedule::Stepping,
}

impl Default for Stepping {
    fn default() -> Self {
        Self::new()
    }
}

impl Stepping {
    /// Creates a controller with stepping disabled.
    pub fn new() -> Self {
        Self {
            inner: bevy_ecs::schedule::Stepping::new(),
        }
    }

    /// Includes a built-in or authored schedule in step-by-step execution.
    pub fn add_schedule(&mut self, schedule: impl ScheduleTarget) -> &mut Self {
        self.inner.add_schedule(schedule.backend_label().backend());
        self
    }

    /// Removes a schedule from step-by-step execution and clears its per-system behavior.
    pub fn remove_schedule(&mut self, schedule: impl ScheduleTarget) -> &mut Self {
        self.inner
            .remove_schedule(schedule.backend_label().backend());
        self
    }

    /// Clears configured behavior for all systems in a schedule.
    pub fn clear_schedule(&mut self, schedule: impl ScheduleTarget) -> &mut Self {
        self.inner
            .clear_schedule(schedule.backend_label().backend());
        self
    }

    /// Enables stepping at the start of the next frame.
    ///
    /// This requires the `debug_stepping` feature on the owning USF crate.
    pub fn enable(&mut self) -> &mut Self {
        self.inner.enable();
        self
    }

    /// Resumes normal execution.
    pub fn disable(&mut self) -> &mut Self {
        self.inner.disable();
        self
    }

    /// Returns whether stepping is currently enabled.
    pub fn is_enabled(&self) -> bool {
        self.inner.is_enabled()
    }

    /// Runs the next system during the next frame while stepping is enabled.
    pub fn step_frame(&mut self) -> &mut Self {
        self.inner.step_frame();
        self
    }

    /// Runs the remaining systems in the current stepping frame.
    pub fn continue_frame(&mut self) -> &mut Self {
        self.inner.continue_frame();
        self
    }

    /// Marks every instance of this system type in a schedule as always-run.
    pub fn always_run<M>(
        &mut self,
        schedule: impl ScheduleTarget,
        system: impl IntoSystem<(), (), M>,
    ) -> &mut Self {
        self.inner
            .always_run(schedule.backend_label().backend(), system);
        self
    }

    /// Marks every instance of this system type in a schedule as never-run.
    pub fn never_run<M>(
        &mut self,
        schedule: impl ScheduleTarget,
        system: impl IntoSystem<(), (), M>,
    ) -> &mut Self {
        self.inner
            .never_run(schedule.backend_label().backend(), system);
        self
    }

    /// Adds a breakpoint to every instance of this system type in a schedule.
    pub fn set_breakpoint<M>(
        &mut self,
        schedule: impl ScheduleTarget,
        system: impl IntoSystem<(), (), M>,
    ) -> &mut Self {
        self.inner
            .set_breakpoint(schedule.backend_label().backend(), system);
        self
    }

    /// Clears configured behavior for every instance of this system type in a schedule.
    pub fn clear_system<M>(
        &mut self,
        schedule: impl ScheduleTarget,
        system: impl IntoSystem<(), (), M>,
    ) -> &mut Self {
        self.inner
            .clear_system(schedule.backend_label().backend(), system);
        self
    }

    /// Clears a breakpoint for every instance of this system type in a schedule.
    pub fn clear_breakpoint<M>(
        &mut self,
        schedule: impl ScheduleTarget,
        system: impl IntoSystem<(), (), M>,
    ) -> &mut Self {
        self.inner
            .clear_breakpoint(schedule.backend_label().backend(), system);
        self
    }
}
