use usf_runtime_workbench::{poc_runtime::gravity_poc, runtime_api::UniverseDefinition, ui};

fn main() {
    let definition = gravity_poc();
    let inventory = definition.inventory();
    let state = definition.instantiate(42);
    ui::run_native("USF Runtime Workbench", state, inventory).expect("run USF Runtime Workbench");
}
