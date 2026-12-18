mod definition;

use usf::runtime::{Universe, UniverseSeed, UsfRuntime};

fn main() {
    let universe = Universe::create(definition::create(), UniverseSeed(42));
    println!("Universe created (seed: {})", universe.seed());
    UsfRuntime::new(universe).run();
}
