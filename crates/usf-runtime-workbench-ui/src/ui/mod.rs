mod action_feedback;
mod browser;
mod canvas_navigation;
mod inspector;
mod menu;
mod numeric_field;
mod pages;
mod panel_bar;
mod runtime;
mod selection;
mod session;
mod slider;
mod value_view;
mod view_controls;
mod viewport;
mod viewport_canvas;
mod viewport_toolbar;
mod viewport_ui;
mod viewport_scene;
pub mod visualization;
mod workspace_layout;

/// Temporary profiling hook for the isolated deep-scale experiment.
#[doc(hidden)]
pub fn profile_bevy_mesh_build(triangles: usize, iterations: usize) -> Vec<f64> {
    viewport_scene::profile_mesh_build(triangles, iterations)
}

use session::WorkbenchSession;

/// A host-authored startup alternative. The workbench owns the picker and
/// replacement flow; the application owns the state factory and meaning.
pub struct WorkbenchScenario {
    pub name: &'static str,
    pub description: &'static str,
    create_state: Box<dyn Fn() -> Box<dyn crate::runtime::RuntimeAccess>>,
    initial_scale: Option<&'static str>,
}

impl WorkbenchScenario {
    pub fn new(
        name: &'static str,
        description: &'static str,
        create_state: impl Fn() -> Box<dyn crate::runtime::RuntimeAccess> + 'static,
    ) -> Self {
        Self {
            name,
            description,
            create_state: Box::new(create_state),
            initial_scale: None,
        }
    }

    pub fn with_initial_scale(mut self, scale: &'static str) -> Self {
        self.initial_scale = Some(scale);
        self
    }

    pub(crate) fn create_state(&self) -> Box<dyn crate::runtime::RuntimeAccess> {
        (self.create_state)()
    }

    pub(crate) fn initial_scale(&self) -> Option<&'static str> {
        self.initial_scale
    }
}

pub fn run_native<State>(title: &'static str, state: State) -> Result<(), String>
where
    State: crate::runtime::RuntimeAccess + 'static,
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
) -> Result<(), String>
where
    State: crate::runtime::RuntimeAccess + 'static,
{
    runtime::run_native(
        title,
        WorkbenchSession::from_state(Box::new(state)),
        scenarios,
    )
}

/// Launches with an application-selected runtime implementation.
pub fn run_native_with_boxed_state(
    title: &'static str,
    state: Box<dyn crate::runtime::RuntimeAccess>,
) -> Result<(), String> {
    runtime::run_native(title, WorkbenchSession::from_state(state), Vec::new())
}
