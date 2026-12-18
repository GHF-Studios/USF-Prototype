fn main() {
    let definition = UniverseDefinition { /* ? */ };
    let seed = UniverseSeed(42);

    let universe = Universe::create(definition, seed);

    UsfRuntime::new(universe).run();
}
