use usf_core::{RuntimeAccess, UniverseDefinition};
use usf_poc::usf_content::scenarios::PocScenario;
use usf_runtime_workbench_ui::ui::{self, WorkbenchScenario};

fn main() {
    // Launch into the first scenario that demonstrates actual scale
    // composition. The compact two-mass case remains available from the
    // scenario menu as the smallest reference scene.
    let initial_scenario = PocScenario::NestedEarthMoon;
    let state = initial_scenario
        .definition()
        .expect("the initial POC scenario is valid")
        .instantiate(42);
    let scenarios = [
        initial_scenario,
        PocScenario::TwoMassDemo,
        PocScenario::SolarSystem,
    ]
    .into_iter()
    .map(|scenario| {
        let workbench_scenario =
            WorkbenchScenario::new(scenario.name(), scenario.description(), move || {
                let definition = scenario
                    .definition()
                    .expect("the selected POC scenario is valid");
                Box::new(definition.instantiate(42)) as Box<dyn RuntimeAccess>
            });
        if scenario == PocScenario::NestedEarthMoon {
            workbench_scenario.with_initial_scale("1")
        } else {
            workbench_scenario
        }
    })
    .collect();

    ui::run_native_with_scenarios("USF", state, scenarios).expect("run USF");
}
