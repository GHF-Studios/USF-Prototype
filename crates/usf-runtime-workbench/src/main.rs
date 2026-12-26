use usf_core::UniverseDefinition;
use usf_poc::usf_content::universes::poc::PocUniverseDefinition;
use usf_runtime_workbench_ui::ui;

fn main() {
    let definition = PocUniverseDefinition::default();
    let state = definition.instantiate(42);
    ui::run_native("USF", state).expect("run USF");
}
