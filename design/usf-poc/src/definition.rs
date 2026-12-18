/// The smallest authored piece of reality we actually want to observe:
/// an eventual cube containing one kilogram of matter at S0.
///
/// Higher scales contain its aggregate generative context, not copies of
/// the cube. This particular quantity is canonical, not randomly sampled.
pub fn create() -> UniverseDefinition {
    let mut definition = UniverseDefinition { /* ? */ };

    // Declaration returns a handle to THIS field, not merely its value type.
    let matter_mass_kg = definition.field::<f64>(
        PerScale,
        UniverseGlobal,
        /* ? */
    );

    definition.kernel(
        /* ? eligible during initial generation at MAX only */
        /* ? allowed to write matter_mass_kg */
        move |ctx: KernelContext| {
            // Writes the scale-wide value at the invocation's scale.
            ctx.write(matter_mass_kg, 1.0);
        },
    );

    // ? Finer-scale generation, including realization of the cube at S0,
    // must use the context established by the larger scales.

    definition
}
