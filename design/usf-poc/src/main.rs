mod definition;

fn main() {
    let universe = Universe::create(definition::create(), UniverseSeed(42));
    UsfRuntime::new(universe).run();
}
