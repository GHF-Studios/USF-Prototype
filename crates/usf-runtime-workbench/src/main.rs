use usf_poc::{PocUniverseDefinition, PocUniverseState, usf_content};
use usf_runtime_workbench_ui::ui::{self, WorkbenchScenario};

fn main() {
    let state = PocUniverseState::new(PocUniverseDefinition::default())
        .expect("authored POC Universe must validate");
    let scenarios = usf_content::scenarios::all()
        .into_iter()
        .map(|scenario| {
            let definition = scenario.definition;
            WorkbenchScenario::new(scenario.name, scenario.description, move || {
                Box::new(
                    PocUniverseState::new(definition.clone())
                        .expect("authored POC scenario must validate"),
                )
            })
        })
        .collect();
    ui::run_native_with_scenarios("USF", state, scenarios).expect("run USF");
}
