use usf_runtime_workbench::{poc_runtime::gravity_poc, runtime_api::UniverseDefinition, ui};

fn main() {
    let state = gravity_poc().instantiate(42);
    ui::run_native("USF Runtime Workbench", state).expect("run USF Runtime Workbench");
}
