pub fn create() -> UniverseDefinition {
    let mut definition = UniverseDefinition { /* ? */ };
    let matter_mass_kg = definition.field::<f64>(PerScale, UniverseGlobal, /* ? */);

    definition.add_system(
        Update,
        KernelDomain { spatial_scale: /* ? S0..=MAX */, /* ? */ },
        move |ctx: &mut KernelContext| {
            if ctx.read(matter_mass_kg, ctx.spatial_scale()).is_some() {
                return;
            }

            let mass = match ctx.parent_scale() {
                None => 1.0,
                Some(parent) => match ctx.read(matter_mass_kg, parent) {
                    Some(mass) => mass,
                    None => return,
                },
            };

            ctx.write(matter_mass_kg, mass);
        },
    );

    /* ? spatial system realizing the cube at S0 */

    definition
}
