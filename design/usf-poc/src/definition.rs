/// One canonical kilogram of matter, eventually realized as a cube at S0.
/// Intermediate scales need only its aggregate generative context.
pub fn create() -> UniverseDefinition {
    let mut definition = UniverseDefinition { /* ? */ };
    let matter_mass_kg = definition.field::<f64>(PerScale, UniverseGlobal, /* ? */);

    // Scale-wide work, registered for Update; one scale per invocation.
    definition.on_scale_update(
        /* ? applicability: MAX down to S0; access grants */
        move |ctx: &mut KernelContext| {
            if ctx.read(matter_mass_kg, ctx.scale()).is_some() {
                return; // This particular field is already initialized.
            }

            let mass = match ctx.parent_scale() {
                None => 1.0, // Canonical root context.
                Some(parent) => match ctx.read(matter_mass_kg, parent) {
                    Some(mass) => mass,
                    None => return, // Parent context not yet established.
                },
            };

            ctx.write(matter_mass_kg, mass);
        },
    );

    // ? Register spatial work at S0 to realize the cube from this context.
    // The mass summaries represent the same matter, not additional mass.

    definition
}
