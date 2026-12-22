use usf_runtime_api::UniverseDefinition;

fn main() {
    let state = usf_poc_runtime::gravity_poc().instantiate(42);
    usf_runtime_workbench_ui::run_native("USF Runtime Workbench", state)
        .expect("run USF Runtime Workbench");
}
