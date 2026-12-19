mod definition;

use usf::runtime::{Universe, UniverseSeed};

fn main() {
    let mut universe = Universe::create(definition::define, UniverseSeed(42));
    println!("Universe created (seed: {})", universe.seed());
    universe.update();
}
