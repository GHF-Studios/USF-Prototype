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
mod visualization;
mod workspace_layout;

use crate::runtime::RuntimeAccess;
use session::WorkbenchSession;

/// A workbench-provided starting state. The UI knows only the label and the
/// factory; the application owns scenario definitions and construction.
pub struct WorkbenchScenario {
    pub name: &'static str,
    pub description: &'static str,
    create_state: Box<dyn Fn() -> Box<dyn RuntimeAccess>>,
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
        }
    }

    pub(crate) fn create_state(&self) -> Box<dyn RuntimeAccess> {
        (self.create_state)()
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
