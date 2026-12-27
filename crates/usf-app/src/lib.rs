//! USF-owned app lifecycle and schedule surface, implemented with a private backend.
#![forbid(unsafe_code)]

extern crate self as usf_app;

mod app;
pub mod common_conditions;
mod condition;
mod error;
mod exit;
mod observer;
mod plugin;
mod schedule;
mod stepping;
mod sub_app;
mod system;
mod task_pool;

pub use app::{App, AppLifecycleState};
pub use condition::SystemCondition;
pub use error::ErrorPolicy;
pub use exit::AppExit;
pub use plugin::{Plugin, PluginGroup, PluginGroupBuilder, Plugins};
pub use schedule::{
    BuiltInSchedule, First, FixedFirst, FixedLast, FixedPostUpdate, FixedPreUpdate, FixedUpdate,
    Last, PostStartup, PostUpdate, PreStartup, PreUpdate, RunFixedMainLoop, Schedule,
    ScheduleCleanupPolicy, ScheduleEdge, ScheduleEditError, ScheduleExecutor,
    ScheduleExecutorError, ScheduleIdentity, ScheduleInspection, ScheduleNode, ScheduleNodeKind,
    SpawnScene, Startup, SystemAccessInspection, SystemTypeAccess, SystemTypeAccessKind, Update,
};
pub use stepping::Stepping;
pub use sub_app::{AppLabel, SubApp, SubAppMut};
#[doc(hidden)]
pub use system::ScheduleTarget;
pub use system::{
    ExclusiveSystem, IntoSystemConfigs, IntoSystemSetConfigs, SystemConfigs, SystemFunction,
    exclusive_system,
};
pub use task_pool::{TaskPoolOptions, TaskPoolPlugin, TaskPoolThreadAssignmentPolicy};
pub use usf_ecs_macros::AppLabel;

pub const SUBSTRATE_VERSION: &str = "0.20.1";

pub mod prelude {
    pub use crate::AppLabel;
    pub use crate::common_conditions::{
        any_component_removed, any_match_filter, any_with_component, condition_changed,
        condition_changed_to, not, on_message, resource_added, resource_changed,
        resource_changed_or_removed, resource_equals, resource_exists, resource_exists_and,
        resource_exists_and_changed, resource_exists_and_equals, resource_removed, run_once,
    };
    pub use crate::exclusive_system;
    pub use crate::plugin_group;
    pub use crate::{
        App, AppExit, AppLifecycleState, BuiltInSchedule, ErrorPolicy, ExclusiveSystem, First,
        FixedFirst, FixedLast, FixedPostUpdate, FixedPreUpdate, FixedUpdate, IntoSystemConfigs,
        IntoSystemSetConfigs, Last, Plugin, PluginGroup, PluginGroupBuilder, Plugins, PostStartup,
        PostUpdate, PreStartup, PreUpdate, RunFixedMainLoop, Schedule, ScheduleCleanupPolicy,
        ScheduleEdge, ScheduleEditError, ScheduleExecutor, ScheduleExecutorError,
        ScheduleInspection, ScheduleNode, ScheduleNodeKind, SpawnScene, Startup, Stepping, SubApp,
        SubAppMut, SystemCondition, SystemConfigs, SystemFunction, TaskPoolOptions, TaskPoolPlugin,
        TaskPoolThreadAssignmentPolicy, Update,
    };
    pub use usf_ecs::prelude::*;
}
