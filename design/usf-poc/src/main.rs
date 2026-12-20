mod definition;
mod gravity;

use usf::{
    runtime::{Universe, UniverseSeed},
    scale::SpatialScale,
};

fn main() {
    let mut universe = Universe::create(definition::define, UniverseSeed(42));
    println!("Universe created (seed: {})", universe.seed());
    for tick in 1..=100 {
        universe.update();
        let masses = universe
            .field::<definition::PointMasses>()
            .read(SpatialScale::new(0))
            .expect("Scale 0 contains the initial point masses");
        println!("tick {tick:03}");
        for (index, body) in masses.iter().enumerate() {
            println!(
                "  mass {index}: position {:?}, velocity {:?}",
                body.position.0, body.velocity.0
            );
        }
    }
}
