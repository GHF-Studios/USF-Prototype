use crate::gravity::{step_masses, PointMass, PointMasses, Vec3};
use usf::{
    field::Field,
    runtime::{DefinitionContext, ScaleContext},
    scale::SpatialScale,
};

pub(super) fn register(definition: &mut DefinitionContext<'_>) {
    let scale_zero = SpatialScale::new(0);
    let mut initial = Field::<PointMasses>::default();
    initial.write(
        scale_zero,
        [
            PointMass {
                mass: 1.0,
                position: Vec3([-1.0, 0.0, 0.0]),
                velocity: Vec3([0.0; 3]),
            },
            PointMass {
                mass: 1.0,
                position: Vec3([1.0, 0.0, 0.0]),
                velocity: Vec3([0.0; 3]),
            },
        ],
    );
    definition.add_field(initial);
    definition.add_scale_system::<PointMasses>(scale_zero..=scale_zero, update);
}

fn update(context: &ScaleContext, masses: &mut Field<PointMasses>) {
    let Some(current) = masses.read(context.scale).cloned() else {
        return;
    };
    masses.write(context.scale, step_masses(&current, 0.01, 1.0, 0.1));
}
