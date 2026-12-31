use usf_poc::{PocUniverseDefinition, PocUniverseState};
use usf_runtime_workbench_ui::ui;

fn main() {
    let state = PocUniverseState::new(PocUniverseDefinition::default())
        .expect("authored POC Universe must validate");
    ui::run_native("USF", state).expect("run USF");
}
