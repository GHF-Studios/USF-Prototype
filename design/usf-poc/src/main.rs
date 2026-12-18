mod definition;

fn main() {
    let definition = definition::create();
    let seed = UniverseSeed(42);

    let universe = Universe::create(definition, seed);

    // Proposed initial contract:
    // MAX is an addressable scale; its declared matter field is unset.
    // No physical generation has happened yet.

    UsfRuntime::new(universe).run();
}

/// First transition we want to be able to observe:
///
/// Before: MAX.matter_mass_kg is unset.
/// Work:   the root-generation kernel runs at MAX.
/// After:  MAX.matter_mass_kg is Some(1.0).
///
/// No cube or child scale has been physically generated yet.
/// The definition, not the USF, establishes this quantity.
///
/// ? How is this first invocation admitted, and how does its successful
/// completion make finer-scale generation eligible?
