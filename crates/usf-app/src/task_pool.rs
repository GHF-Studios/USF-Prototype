use std::sync::Arc;

use crate::{App, Plugin};

/// Thread allocation policy for one of the default task pools.
#[derive(Clone)]
pub struct TaskPoolThreadAssignmentPolicy {
    /// Force using at least this many threads.
    pub min_threads: usize,
    /// Never use more than this many threads for this pool.
    pub max_threads: usize,
    /// Target this fraction of the available cores, then clamp to the limits.
    pub percent: f32,
    /// Callback invoked as each pool thread starts. Ignored on web targets.
    pub on_thread_spawn: Option<Arc<dyn Fn() + Send + Sync + 'static>>,
    /// Callback invoked as each pool thread terminates. Ignored on web targets.
    pub on_thread_destroy: Option<Arc<dyn Fn() + Send + Sync + 'static>>,
}

impl std::fmt::Debug for TaskPoolThreadAssignmentPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskPoolThreadAssignmentPolicy")
            .field("min_threads", &self.min_threads)
            .field("max_threads", &self.max_threads)
            .field("percent", &self.percent)
            .finish()
    }
}

impl Default for TaskPoolThreadAssignmentPolicy {
    fn default() -> Self {
        Self {
            min_threads: 1,
            max_threads: 4,
            percent: 0.25,
            on_thread_spawn: None,
            on_thread_destroy: None,
        }
    }
}

impl From<TaskPoolThreadAssignmentPolicy> for bevy_app::TaskPoolThreadAssignmentPolicy {
    fn from(value: TaskPoolThreadAssignmentPolicy) -> Self {
        Self {
            min_threads: value.min_threads,
            max_threads: value.max_threads,
            percent: value.percent,
            on_thread_spawn: value.on_thread_spawn,
            on_thread_destroy: value.on_thread_destroy,
        }
    }
}

/// Configuration for Bevy's global I/O, async-compute, and compute pools.
#[derive(Clone, Debug)]
pub struct TaskPoolOptions {
    /// Minimum total thread count across the pools.
    pub min_total_threads: usize,
    /// Maximum total thread count across the pools.
    pub max_total_threads: usize,
    /// I/O pool allocation policy.
    pub io: TaskPoolThreadAssignmentPolicy,
    /// Async-compute pool allocation policy.
    pub async_compute: TaskPoolThreadAssignmentPolicy,
    /// Compute pool allocation policy.
    pub compute: TaskPoolThreadAssignmentPolicy,
}

impl Default for TaskPoolOptions {
    fn default() -> Self {
        Self {
            min_total_threads: 1,
            max_total_threads: usize::MAX,
            io: TaskPoolThreadAssignmentPolicy::default(),
            async_compute: TaskPoolThreadAssignmentPolicy::default(),
            compute: TaskPoolThreadAssignmentPolicy {
                min_threads: 1,
                max_threads: usize::MAX,
                percent: 1.0,
                on_thread_spawn: None,
                on_thread_destroy: None,
            },
        }
    }
}

impl TaskPoolOptions {
    /// Configure all default pools to share a fixed total number of threads.
    pub fn with_num_threads(thread_count: usize) -> Self {
        Self {
            min_total_threads: thread_count,
            max_total_threads: thread_count,
            ..Self::default()
        }
    }
}

impl From<TaskPoolOptions> for bevy_app::TaskPoolOptions {
    fn from(value: TaskPoolOptions) -> Self {
        Self {
            min_total_threads: value.min_total_threads,
            max_total_threads: value.max_total_threads,
            io: value.io.into(),
            async_compute: value.async_compute.into(),
            compute: value.compute.into(),
        }
    }
}

/// Initializes the global task pools used by asynchronous and parallel ECS work.
///
/// Add this plugin before starting async tasks. It installs the backend's pool
/// maintenance system in the app's final schedule on native targets.
#[derive(Clone, Debug, Default)]
pub struct TaskPoolPlugin {
    pub options: TaskPoolOptions,
}

impl TaskPoolPlugin {
    pub fn new(options: TaskPoolOptions) -> Self {
        Self { options }
    }
}

impl Plugin for TaskPoolPlugin {
    fn build(&self, app: &mut App) {
        app.inner.add_plugins(bevy_app::TaskPoolPlugin {
            task_pool_options: self.options.clone().into(),
        });
    }
}
