mod action_feedback;
mod browser;
mod canvas_navigation;
mod chart_transform;
mod inspector;
mod menu;
mod numeric_field;
mod pages;
mod panel_bar;
mod runtime;
mod scale_navigation;
mod selection;
mod session;
mod slider;
mod value_view;
mod view_controls;
mod viewport;
mod viewport_canvas;
mod viewport_toolbar;
mod viewport_ui;
pub mod visualization;
mod workspace_layout;

use crate::runtime::RuntimeAccess;
use session::WorkbenchSession;

/// A workbench-provided starting state. The UI knows only the label and the
/// factory; the application owns scenario definitions and construction.
pub struct WorkbenchScenario {
    pub name: &'static str,
    pub description: &'static str,
    create_state: Box<dyn Fn() -> Box<dyn RuntimeAccess>>,
    initial_scale: Option<&'static str>,
    active_for_state: bool,
}

impl WorkbenchScenario {
    pub fn new(
        name: &'static str,
        description: &'static str,
        create_state: impl Fn() -> Box<dyn RuntimeAccess> + 'static,
    ) -> Self {
        Self {
            name,
            description,
            create_state: Box::new(create_state),
            initial_scale: None,
            active_for_state: false,
        }
    }

    /// Marks the scenario whose runtime state is already installed at launch.
    pub fn with_active_state(mut self) -> Self {
        self.active_for_state = true;
        self
    }

    /// Suggests the scale to inspect when this scenario is first loaded.
    /// This affects only the workbench's observation context.
    pub fn with_initial_scale(mut self, scale: &'static str) -> Self {
        self.initial_scale = Some(scale);
        self
    }

    pub(crate) fn create_state(&self) -> Box<dyn RuntimeAccess> {
        (self.create_state)()
    }

    pub(crate) fn initial_scale(&self) -> Option<&'static str> {
        self.initial_scale
    }

    pub(crate) fn has_active_state(&self) -> bool {
        self.active_for_state
    }
}

pub fn run_native<State>(title: &'static str, state: State) -> eframe::Result
where
    State: RuntimeAccess + 'static,
{
    runtime::run_native(
        title,
        WorkbenchSession::from_state(Box::new(state)),
        Vec::new(),
    )
}

pub fn run_native_with_scenarios<State>(
    title: &'static str,
    state: State,
    scenarios: Vec<WorkbenchScenario>,
) -> eframe::Result
where
    State: RuntimeAccess + 'static,
{
    runtime::run_native(
        title,
        WorkbenchSession::from_state(Box::new(state)),
        scenarios,
    )
}

/// Launches with an application-selected runtime implementation behind the
/// same observation/command contract used by scenario switching.
pub fn run_native_with_boxed_state(
    title: &'static str,
    state: Box<dyn RuntimeAccess>,
    scenarios: Vec<WorkbenchScenario>,
) -> eframe::Result {
    runtime::run_native(title, WorkbenchSession::from_state(state), scenarios)
}

/// Launches with application-defined visualization providers. Built-in
/// providers remain available when the supplied registry starts from
/// `ProviderRegistry::builtins()`.
pub fn run_native_with_boxed_state_and_providers(
    title: &'static str,
    state: Box<dyn RuntimeAccess>,
    scenarios: Vec<WorkbenchScenario>,
    providers: visualization::providers::ProviderRegistry,
) -> eframe::Result {
    runtime::run_native_with_provider_registry(
        title,
        WorkbenchSession::from_state(state),
        scenarios,
        providers,
    )
}
