use usf_runtime_workbench_api::UniverseDefinition;

fn main() {
    let state = usf_gravity_runtime_adapter::gravity_poc().instantiate(42);
    usf_runtime_workbench_ui::run_native("USF Runtime Workbench", state)
        .expect("run USF Runtime Workbench");
}
