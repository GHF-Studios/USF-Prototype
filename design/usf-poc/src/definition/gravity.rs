use crate::gravity::{GravityError, GravitySettings, PointMass, PointMasses, step_masses};
use std::sync::{Arc, Mutex};
use usf::{field::Field, runtime::DefinitionContext, scale::SpatialScale};

pub(super) fn register(
    definition: &mut DefinitionContext<'_>,
    settings: GravitySettings,
    initial_masses: Vec<PointMass>,
    step_error: Arc<Mutex<Option<GravityError>>>,
) {
    let scale_zero = SpatialScale::new(0);
    let mut initial = Field::<PointMasses>::default();
    initial.write(scale_zero, initial_masses);
    definition.add_field(initial);
    definition.add_scale_system::<PointMasses>(scale_zero..=scale_zero, move |context, masses| {
        let Some(current) = masses.read(context.scale).cloned() else {
            return;
        };
        match step_masses(&current, settings) {
            Ok(next) => masses.write(context.scale, next),
            Err(error) => {
                if let Ok(mut status) = step_error.lock() {
                    *status = Some(error);
                }
            }
        }
    });
}
