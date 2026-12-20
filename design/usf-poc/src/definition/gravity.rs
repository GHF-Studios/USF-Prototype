use crate::gravity::{step_masses, GravitySettings, PointMass, PointMasses};
use usf::{field::Field, runtime::DefinitionContext, scale::SpatialScale};

pub(super) fn register(
    definition: &mut DefinitionContext<'_>,
    settings: GravitySettings,
    initial_masses: [PointMass; 2],
) {
    let scale_zero = SpatialScale::new(0);
    let mut initial = Field::<PointMasses>::default();
    initial.write(scale_zero, initial_masses);
    definition.add_field(initial);
    definition.add_scale_system::<PointMasses>(scale_zero..=scale_zero, move |context, masses| {
        let Some(current) = masses.read(context.scale).copied() else {
            return;
        };
        masses.write(
            context.scale,
            step_masses(
                &current,
                settings.dt,
                settings.gravitational_constant,
                settings.softening,
            ),
        );
    });
}
