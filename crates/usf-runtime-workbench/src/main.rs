use usf_poc::usf_content::scenarios::PocScenario;
use usf_runtime_workbench_ui::ui::{self, WorkbenchScenario};

fn main() {
    // Launch into the first scenario that demonstrates actual scale
    // composition. The compact two-mass case remains available from the
    // scenario menu as the smallest reference scene.
    let initial_scenario = PocScenario::NestedEarthMoon;
    let state = initial_scenario.runtime(42);
    let scenarios = PocScenario::ALL
        .iter()
        .copied()
        .map(|scenario| {
            let workbench_scenario =
                WorkbenchScenario::new(scenario.name(), scenario.description(), move || {
                    scenario.runtime(42)
                });
            if let Some(scale) = scenario.initial_scale() {
                workbench_scenario.with_initial_scale(scale)
            } else {
                workbench_scenario
            }
        })
        .collect();

    ui::run_native_with_boxed_state("USF", state, scenarios).expect("run USF");
}
