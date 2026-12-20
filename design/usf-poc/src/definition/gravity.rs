use crate::{
    composition::Context,
    gravity::{step_masses, PointMass},
};
use usf::{
    domain::PerScale,
    field::{Field, FieldKey},
    scale::SpatialScale,
};

pub(crate) fn initialize_point_masses<K>(context: &mut Context<'_, '_>)
where
    K: FieldKey<Value = Vec<PointMass>, Domain = PerScale>,
{
    let scale_zero = SpatialScale::new(0);
    let mut initial = Field::<K>::default();
    initial.write(scale_zero, std::mem::take(&mut context.initial_masses));
    context.definition.add_field(initial);
}

pub(crate) fn advance_point_masses<K>(context: &mut Context<'_, '_>)
where
    K: FieldKey<Value = Vec<PointMass>, Domain = PerScale>,
{
    let settings = context.settings;
    let step_error = context.step_error.clone();
    let scale_zero = SpatialScale::new(0);
    context
        .definition
        .add_scale_system::<K>(scale_zero..=scale_zero, move |context, masses| {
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
