mod cosmogenesis;

use usf::{Scale, Universe, UniverseSeed};

fn main() {
    let universe = Universe::create(cosmogenesis::definition(), UniverseSeed(42));
    let mut runtime = universe.into_runtime();

    println!(
        "before: {:?}",
        runtime.read_field(cosmogenesis::COSMOLOGICAL_SEED, Scale::SMax)
    );
    runtime.update();
    println!(
        "after: {:?}",
        runtime.read_field(cosmogenesis::COSMOLOGICAL_SEED, Scale::SMax)
    );
}
