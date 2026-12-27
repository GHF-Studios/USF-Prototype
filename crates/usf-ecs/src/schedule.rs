use core::{fmt::Debug, hash::Hash};

/// How schedule construction reports a detected condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    /// Do not log or report the condition.
    Ignore,
    /// Log the condition while allowing the schedule to build.
    Warn,
    /// Log the condition and fail schedule construction.
    Error,
}

/// Controls schedule graph validation, deferred synchronization, and diagnostics.
/// These settings are applied to schedules that exist when configured; schedules
/// added later keep their own defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduleBuildSettings {
    pub ambiguity_detection: LogLevel,
    pub hierarchy_detection: LogLevel,
    pub auto_insert_apply_deferred: bool,
    pub use_shortnames: bool,
    pub report_sets: bool,
}

impl Default for ScheduleBuildSettings {
    fn default() -> Self {
        Self {
            ambiguity_detection: LogLevel::Ignore,
            hierarchy_detection: LogLevel::Warn,
            auto_insert_apply_deferred: true,
            use_shortnames: true,
            report_sets: true,
        }
    }
}

/// A label that identifies a schedule in an app. User types derive
/// `usf_ecs::ScheduleLabel`; the adapter below supplies backend identity.
pub trait ScheduleLabel: Clone + Debug + Eq + Hash + Send + Sync + 'static {}

/// A label used to group systems for ordering and configuration.
pub trait SystemSet: Clone + Debug + Eq + Hash + Send + Sync + 'static {}

/// Private-to-the-contract bridge that lets authored labels participate in
/// backend schedules without requiring the authored type to implement backend traits.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq, Hash, bevy_ecs::schedule::ScheduleLabel)]
pub struct BackendScheduleLabel<T: ScheduleLabel>(pub T);

#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq, Hash, bevy_ecs::schedule::SystemSet)]
pub struct BackendSystemSet<T: SystemSet>(pub T);
