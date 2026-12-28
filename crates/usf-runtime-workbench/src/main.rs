use usf_core::{RuntimeAccess, UniverseDefinition};
use usf_poc::usf_content::scenarios::PocScenario;
use usf_runtime_workbench_ui::ui::{self, WorkbenchScenario};

fn main() {
    let state = PocScenario::TwoMassDemo
        .definition()
        .expect("the default POC scenario is valid")
        .instantiate(42);
    let scenarios = PocScenario::ALL
        .iter()
        .copied()
        .map(|scenario| {
            WorkbenchScenario::new(scenario.name(), scenario.description(), move || {
                let definition = scenario
                    .definition()
                    .expect("the selected POC scenario is valid");
                Box::new(definition.instantiate(42)) as Box<dyn RuntimeAccess>
            })
        })
        .collect();

    ui::run_native_with_scenarios("USF", state, scenarios).expect("run USF");
}
