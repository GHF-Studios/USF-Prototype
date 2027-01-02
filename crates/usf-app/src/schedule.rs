/// Built-in execution strategies for a schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleExecutor {
    /// Run ready systems on the calling thread.
    SingleThreaded,
    /// Run independent systems concurrently when the app was built with the
    /// `multi_threaded` feature.
    MultiThreaded,
}

/// A requested schedule execution strategy is unavailable in this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleExecutorError {
    /// The requested schedule has not been initialized in this app.
    ScheduleNotFound,
    /// The app was built without the `multi_threaded` feature.
    MultiThreadedUnavailable,
}

impl core::fmt::Display for ScheduleExecutorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ScheduleNotFound => f.write_str("schedule was not found in the app"),
            Self::MultiThreadedUnavailable => {
                f.write_str("multi-threaded schedule execution is unavailable in this build")
            }
        }
    }
}

impl core::error::Error for ScheduleExecutorError {}

/// How much schedule structure to remove with a system set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScheduleCleanupPolicy {
    /// Remove the set and its systems, preserving transitive ordering where
    /// possible. Nested sets are retained.
    #[default]
    RemoveSetAndSystems,
    /// Remove only the systems in the set and preserve the set itself.
    RemoveSystemsOnly,
    /// Remove the set and its systems without repairing transitive ordering.
    RemoveSetAndSystemsAllowBreakages,
    /// Remove only the systems without repairing transitive ordering.
    RemoveSystemsOnlyAllowBreakages,
}

/// Failure while editing an app schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleEditError {
    /// The schedule graph must be initialized before this edit can be applied.
    Uninitialized,
    /// The requested set is not present in the schedule.
    SetNotFound,
    /// The requested schedule is not present in the app.
    ScheduleNotFound,
    /// The schedule failed to rebuild after the edit.
    ScheduleBuildFailed,
}

impl ScheduleCleanupPolicy {
    pub(crate) fn backend(self) -> bevy_ecs::schedule::ScheduleCleanupPolicy {
        use bevy_ecs::schedule::ScheduleCleanupPolicy as Backend;
        match self {
            Self::RemoveSetAndSystems => Backend::RemoveSetAndSystems,
            Self::RemoveSystemsOnly => Backend::RemoveSystemsOnly,
            Self::RemoveSetAndSystemsAllowBreakages => Backend::RemoveSetAndSystemsAllowBreakages,
            Self::RemoveSystemsOnlyAllowBreakages => Backend::RemoveSystemsOnlyAllowBreakages,
        }
    }
}

impl ScheduleEditError {
    pub(crate) fn from_backend(error: bevy_ecs::schedule::ScheduleError) -> Self {
        use bevy_ecs::schedule::ScheduleError as Backend;
        match error {
            Backend::Uninitialized => Self::Uninitialized,
            Backend::SetNotFound => Self::SetNotFound,
            Backend::ScheduleNotFound => Self::ScheduleNotFound,
            Backend::ScheduleBuildError(_) => Self::ScheduleBuildFailed,
        }
    }
}

impl core::fmt::Display for ScheduleEditError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Uninitialized => f.write_str("schedule must be initialized before editing"),
            Self::SetNotFound => f.write_str("system set was not found in the schedule"),
            Self::ScheduleNotFound => f.write_str("schedule was not found in the app"),
            Self::ScheduleBuildFailed => f.write_str("schedule failed to rebuild after editing"),
        }
    }
}

impl core::error::Error for ScheduleEditError {}

/// A copy-out view of the executable systems in one schedule.
///
/// `execution_order` is absent until the backend has initialized the schedule,
/// and while the graph is dirty after an edit. Inspection never initializes or
/// rebuilds the schedule. Graph node names come from the current graph; names
/// may be placeholders when debug names are disabled in the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleInspection {
    /// Number of systems registered in the schedule, initialized or not.
    pub system_count: usize,
    /// Whether the graph has changed since its last build.
    pub schedule_is_dirty: bool,
    /// Executable order when initialized and current; otherwise absent.
    pub execution_order: Option<Vec<String>>,
    /// Number of hierarchy edges between schedule systems and sets.
    pub hierarchy_edge_count: usize,
    /// Number of explicit dependency edges in the schedule graph.
    pub dependency_edge_count: usize,
    /// Count of detected conflicting system pairs once the schedule is built.
    pub conflicting_system_pairs: Option<usize>,
    /// Schedule systems and sets, assigned IDs that are stable only within
    /// this copied inspection value.
    pub nodes: Vec<ScheduleNode>,
    /// Parent/child edges between systems and sets.
    pub hierarchy_edges: Vec<ScheduleEdge>,
    /// Explicit ordering edges between systems and sets.
    pub dependency_edges: Vec<ScheduleEdge>,
    /// Executable order as inspection-local node IDs. Absent before build or
    /// while the graph is dirty.
    pub execution_order_nodes: Option<Vec<usize>>,
    /// Per-system registered-type access from the initialized schedule.
    /// Absent until the graph is initialized and clean.
    pub system_access: Option<Vec<SystemAccessInspection>>,
}

/// Copy-out of one system's component/resource access declaration.
///
/// Bevy currently reports both components and resources through the same
/// registered-type access IDs, so `type_name` intentionally does not claim a
/// component-versus-resource category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemAccessInspection {
    pub system_name: String,
    /// `true` means the backend reports an unbounded or exclusive world
    /// access, for which a finite list cannot be produced.
    pub unbounded: bool,
    pub accesses: Vec<SystemTypeAccess>,
}

/// One registered type read or written by a scheduled system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemTypeAccess {
    pub type_name: String,
    pub kind: SystemTypeAccessKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemTypeAccessKind {
    Read,
    Write,
    Archetypal,
}

/// A system or set in a copied [`ScheduleInspection`]. Its numeric ID is local
/// to that inspection value and carries no backend identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleNode {
    pub id: usize,
    pub name: String,
    pub kind: ScheduleNodeKind,
}

/// Kind of a schedule graph node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleNodeKind {
    System,
    Set,
}

/// A directed edge in a copied [`ScheduleInspection`] graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduleEdge {
    pub from: usize,
    pub to: usize,
}

/// Opaque identity for a schedule accepted by [`App`](crate::App).
///
/// This lets the app surface bridge built-in and authored labels without
/// making the backend's interned-label type part of a public signature.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct ScheduleIdentity(bevy_ecs::schedule::InternedScheduleLabel);

impl ScheduleIdentity {
    pub(crate) fn new(label: bevy_ecs::schedule::InternedScheduleLabel) -> Self {
        Self(label)
    }

    pub(crate) fn backend(self) -> bevy_ecs::schedule::InternedScheduleLabel {
        self.0
    }
}

impl ScheduleInspection {
    pub(crate) fn from_backend(
        schedule: &bevy_ecs::schedule::Schedule,
        world: &bevy_ecs::world::World,
    ) -> Self {
        use bevy_ecs::schedule::NodeId;

        let schedule_is_dirty = schedule.is_changed();
        let hierarchy = schedule.graph().hierarchy().graph();
        let dependency = schedule.graph().dependency().graph();
        let mut backend_nodes: Vec<_> = hierarchy.nodes().chain(dependency.nodes()).collect();
        backend_nodes.sort_unstable();
        backend_nodes.dedup();
        let systems = (!schedule_is_dirty)
            .then(|| {
                schedule.systems().ok().map(|systems| {
                    systems
                        .map(|(key, system)| (key, system.name().to_string()))
                        .collect::<Vec<_>>()
                })
            })
            .flatten();
        let local_id = |node: NodeId| backend_nodes.binary_search(&node).ok();
        let nodes = backend_nodes
            .iter()
            .enumerate()
            .map(|(id, node)| ScheduleNode {
                id,
                name: match node {
                    NodeId::System(key) => systems
                        .as_ref()
                        .and_then(|systems| {
                            systems
                                .iter()
                                .find(|(system_key, _)| system_key == key)
                                .map(|(_, name)| name.clone())
                        })
                        .or_else(|| {
                            schedule
                                .graph()
                                .systems
                                .get(*key)
                                .map(|_| schedule.graph().get_node_name(node))
                        })
                        .unwrap_or_else(|| format!("Removed system {id}")),
                    NodeId::Set(key) if schedule.graph().system_sets.get(*key).is_some() => {
                        schedule.graph().get_node_name(node)
                    }
                    NodeId::Set(_) => format!("Removed set {id}"),
                },
                kind: if node.is_system() {
                    ScheduleNodeKind::System
                } else {
                    ScheduleNodeKind::Set
                },
            })
            .collect();
        let edges = |graph: &bevy_ecs::schedule::graph::DiGraph<NodeId>| {
            graph
                .all_edges()
                .filter_map(|(from, to)| {
                    Some(ScheduleEdge {
                        from: local_id(from)?,
                        to: local_id(to)?,
                    })
                })
                .collect()
        };
        let initialized = systems.is_some();
        let execution_order_nodes = systems.as_ref().and_then(|systems| {
            systems
                .iter()
                .map(|(key, _)| local_id(NodeId::System(*key)))
                .collect::<Option<Vec<_>>>()
        });
        let execution_order = systems.as_ref().and_then(|systems| {
            execution_order_nodes
                .as_ref()
                .map(|_| systems.iter().map(|(_, name)| name.clone()).collect())
        });
        let system_access = (initialized && !schedule_is_dirty).then(|| {
            schedule
                .systems_with_access()
                .ok()
                .into_iter()
                .flatten()
                .map(|(_, system)| {
                    let name = system.system().name().to_string();
                    let access = system.access();
                    let mut unbounded = access.is_exclusive();
                    let accesses = match access {
                        bevy_ecs::system::SystemAccess::None => Vec::new(),
                        bevy_ecs::system::SystemAccess::Exclusive => Vec::new(),
                        bevy_ecs::system::SystemAccess::Shared(filtered) => {
                            match filtered.combined_access().try_iter_access() {
                                Ok(items) => items
                                    .map(|item| {
                                        use bevy_ecs::query::ComponentAccessKind as Backend;
                                        let kind = match item {
                                            Backend::Shared(_) => SystemTypeAccessKind::Read,
                                            Backend::Exclusive(_) => SystemTypeAccessKind::Write,
                                            Backend::Archetypal(_) => {
                                                SystemTypeAccessKind::Archetypal
                                            }
                                        };
                                        SystemTypeAccess {
                                            type_name: world
                                                .components()
                                                .get_name(*item.index())
                                                .map(|name| name.to_string())
                                                .unwrap_or_else(|| {
                                                    "<unnamed registered type>".into()
                                                }),
                                            kind,
                                        }
                                    })
                                    .collect(),
                                Err(_) => {
                                    unbounded = true;
                                    Vec::new()
                                }
                            }
                        }
                    };
                    SystemAccessInspection {
                        system_name: name,
                        unbounded,
                        accesses,
                    }
                })
                .collect()
        });
        Self {
            system_count: schedule.graph().systems.len(),
            schedule_is_dirty,
            execution_order,
            hierarchy_edge_count: schedule.graph().hierarchy().graph().edge_count(),
            dependency_edge_count: schedule.graph().dependency().graph().edge_count(),
            conflicting_system_pairs: (initialized && !schedule_is_dirty)
                .then(|| schedule.graph().conflicting_systems().len()),
            nodes,
            hierarchy_edges: edges(hierarchy),
            dependency_edges: edges(dependency),
            execution_order_nodes,
            system_access,
        }
    }
}

impl ScheduleExecutor {
    pub(crate) fn validate(self) -> Result<(), ScheduleExecutorError> {
        match self {
            Self::SingleThreaded => Ok(()),
            Self::MultiThreaded => {
                #[cfg(feature = "multi_threaded")]
                {
                    Ok(())
                }
                #[cfg(not(feature = "multi_threaded"))]
                {
                    Err(ScheduleExecutorError::MultiThreadedUnavailable)
                }
            }
        }
    }

    pub(crate) fn apply(self, schedule: &mut bevy_ecs::schedule::Schedule) {
        match self {
            Self::SingleThreaded => {
                schedule.set_executor(bevy_ecs::schedule::SingleThreadedExecutor::new());
            }
            Self::MultiThreaded => {
                #[cfg(feature = "multi_threaded")]
                schedule.set_executor(bevy_ecs::schedule::MultiThreadedExecutor::new());
                #[cfg(not(feature = "multi_threaded"))]
                unreachable!("availability is checked before modifying the schedule");
            }
        }
    }
}

pub(crate) fn backend_build_settings(
    settings: usf_ecs::ScheduleBuildSettings,
) -> bevy_ecs::schedule::ScheduleBuildSettings {
    use bevy_ecs::schedule::LogLevel as BackendLogLevel;

    let log_level = |level| match level {
        usf_ecs::LogLevel::Ignore => BackendLogLevel::Ignore,
        usf_ecs::LogLevel::Warn => BackendLogLevel::Warn,
        usf_ecs::LogLevel::Error => BackendLogLevel::Error,
    };

    let mut backend = bevy_ecs::schedule::ScheduleBuildSettings::default();
    backend.ambiguity_detection = log_level(settings.ambiguity_detection);
    backend.hierarchy_detection = log_level(settings.hierarchy_detection);
    backend.auto_insert_apply_deferred = settings.auto_insert_apply_deferred;
    backend.use_shortnames = settings.use_shortnames;
    backend.report_sets = settings.report_sets;
    backend
}

/// A custom schedule constructed from a USF label. Scheduling operations are
/// available here and on `App`; the backend schedule stays private.
pub struct Schedule {
    pub(crate) inner: bevy_ecs::schedule::Schedule,
}

impl Schedule {
    pub fn new<L: usf_ecs::ScheduleLabel>(label: L) -> Self {
        Self {
            inner: bevy_ecs::schedule::Schedule::new(usf_ecs::BackendScheduleLabel(label)),
        }
    }

    /// Add systems and their fluent configuration to this schedule.
    pub fn add_systems<M>(&mut self, systems: impl crate::IntoSystemConfigs<M>) -> &mut Self {
        self.inner.add_systems(systems.into_usf_configs().inner);
        self
    }

    /// Configure authored system-set labels in this schedule.
    pub fn configure_sets(&mut self, sets: impl crate::IntoSystemSetConfigs) -> &mut Self {
        self.inner.configure_sets(sets.into_usf_set_configs().inner);
        self
    }

    /// Apply schedule validation and deferred synchronization settings.
    pub fn set_build_settings(&mut self, settings: usf_ecs::ScheduleBuildSettings) -> &mut Self {
        self.inner
            .set_build_settings(crate::schedule::backend_build_settings(settings));
        self
    }

    /// Choose how ready systems execute.
    pub fn set_executor(
        &mut self,
        executor: ScheduleExecutor,
    ) -> Result<&mut Self, ScheduleExecutorError> {
        executor.validate()?;
        executor.apply(&mut self.inner);
        Ok(self)
    }

    /// Build this schedule against the supplied world if it has not already
    /// been initialized. A schedule initialized here must later run against
    /// that same world instance; create a fresh schedule for another world.
    pub fn initialize(
        &mut self,
        world: &mut usf_ecs::WorldMut<'_>,
    ) -> Result<(), ScheduleEditError> {
        self.inner
            .initialize(usf_ecs::__private::backend_world_mut(world))
            .map(|_| ())
            .map_err(|_| ScheduleEditError::ScheduleBuildFailed)
    }

    /// Run this schedule directly against the supplied world. If initialized
    /// already, the supplied world must be the same world instance.
    pub fn run(&mut self, world: &mut usf_ecs::WorldMut<'_>) {
        self.inner.run(usf_ecs::__private::backend_world_mut(world));
    }

    pub(crate) fn into_backend(self) -> bevy_ecs::schedule::Schedule {
        self.inner
    }
}

/// Built-in application schedule phases. These names represent distinct
/// phases of one app update; use `FixedUpdate` for fixed-step simulation work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltInSchedule {
    PreStartup,
    Startup,
    PostStartup,
    First,
    PreUpdate,
    RunFixedMainLoop,
    FixedFirst,
    FixedPreUpdate,
    Update,
    FixedUpdate,
    FixedPostUpdate,
    FixedLast,
    SpawnScene,
    PostUpdate,
    Last,
}

// Match Bevy's convenient `add_systems(Update, ...)` value names while keeping
// one USF-owned schedule identity and conversion point.
#[allow(non_upper_case_globals)]
pub const PreStartup: BuiltInSchedule = BuiltInSchedule::PreStartup;
#[allow(non_upper_case_globals)]
pub const Startup: BuiltInSchedule = BuiltInSchedule::Startup;
#[allow(non_upper_case_globals)]
pub const PostStartup: BuiltInSchedule = BuiltInSchedule::PostStartup;
#[allow(non_upper_case_globals)]
pub const First: BuiltInSchedule = BuiltInSchedule::First;
#[allow(non_upper_case_globals)]
pub const PreUpdate: BuiltInSchedule = BuiltInSchedule::PreUpdate;
#[allow(non_upper_case_globals)]
pub const RunFixedMainLoop: BuiltInSchedule = BuiltInSchedule::RunFixedMainLoop;
#[allow(non_upper_case_globals)]
pub const FixedFirst: BuiltInSchedule = BuiltInSchedule::FixedFirst;
#[allow(non_upper_case_globals)]
pub const FixedPreUpdate: BuiltInSchedule = BuiltInSchedule::FixedPreUpdate;
#[allow(non_upper_case_globals)]
pub const Update: BuiltInSchedule = BuiltInSchedule::Update;
#[allow(non_upper_case_globals)]
pub const FixedUpdate: BuiltInSchedule = BuiltInSchedule::FixedUpdate;
#[allow(non_upper_case_globals)]
pub const FixedPostUpdate: BuiltInSchedule = BuiltInSchedule::FixedPostUpdate;
#[allow(non_upper_case_globals)]
pub const FixedLast: BuiltInSchedule = BuiltInSchedule::FixedLast;
#[allow(non_upper_case_globals)]
pub const SpawnScene: BuiltInSchedule = BuiltInSchedule::SpawnScene;
#[allow(non_upper_case_globals)]
pub const PostUpdate: BuiltInSchedule = BuiltInSchedule::PostUpdate;
#[allow(non_upper_case_globals)]
pub const Last: BuiltInSchedule = BuiltInSchedule::Last;

impl BuiltInSchedule {
    pub(crate) fn backend_label(self) -> ScheduleIdentity {
        use bevy_ecs::schedule::ScheduleLabel as _;
        ScheduleIdentity::new(match self {
            Self::PreStartup => bevy_app::PreStartup.intern(),
            Self::Startup => bevy_app::Startup.intern(),
            Self::PostStartup => bevy_app::PostStartup.intern(),
            Self::First => bevy_app::First.intern(),
            Self::PreUpdate => bevy_app::PreUpdate.intern(),
            Self::RunFixedMainLoop => bevy_app::RunFixedMainLoop.intern(),
            Self::FixedFirst => bevy_app::FixedFirst.intern(),
            Self::FixedPreUpdate => bevy_app::FixedPreUpdate.intern(),
            Self::Update => bevy_app::Update.intern(),
            Self::FixedUpdate => bevy_app::FixedUpdate.intern(),
            Self::FixedPostUpdate => bevy_app::FixedPostUpdate.intern(),
            Self::FixedLast => bevy_app::FixedLast.intern(),
            Self::SpawnScene => bevy_app::SpawnScene.intern(),
            Self::PostUpdate => bevy_app::PostUpdate.intern(),
            Self::Last => bevy_app::Last.intern(),
        })
    }
}
