use usf_poc::usf_content::scenarios::PocScenario;
use usf_runtime_workbench_ui::ui::{self, WorkbenchScenario};

fn main() {
    // The branch's acceptance scene is one cube across the full declared
    // scale range. Keep other POC scenarios available from the scenario menu.
    let initial_scenario = PocScenario::CosmicCube;
    let state = initial_scenario.runtime(42);
    let scenarios = PocScenario::ALL
        .iter()
        .copied()
        .map(|scenario| {
            let workbench_scenario =
                WorkbenchScenario::new(scenario.name(), scenario.description(), move || {
                    scenario.runtime(42)
                });
            let workbench_scenario = if scenario == initial_scenario {
                workbench_scenario.with_active_state()
            } else {
                workbench_scenario
            };
            if let Some(scale) = scenario.initial_scale() {
                workbench_scenario.with_initial_scale(scale)
            } else {
                workbench_scenario
            }
        })
        .collect();

    ui::run_native_with_boxed_state("USF", state, scenarios).expect("run USF");
}
