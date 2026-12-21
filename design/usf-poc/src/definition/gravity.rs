use std::sync::{Arc, Mutex};

use crate::{
    composition::Context,
    gravity::PointMass,
    orbital::OrbitalSemantics,
    runtime::SpatialScale,
};
use usf::field::{Field, FieldKey};

pub(crate) fn initialize_point_masses<K>(
    context: &mut Context<'_, '_>,
    initial_masses: Vec<PointMass>,
) where
    K: FieldKey<Value = Vec<PointMass>, Address = SpatialScale> + 'static,
{
    let scale_zero = SpatialScale::new(0);
    let mut initial = Field::<K>::default();
    initial.write(scale_zero, initial_masses);
    context.definition.add_field(initial);
}

pub(crate) fn take_initial_masses(context: &mut Context<'_, '_>) -> Vec<PointMass> {
    std::mem::take(&mut context.initial_masses)
}

// The checked-in POC graph selects `scene`; this adapter is an alternate authored graph variant.
#[allow(dead_code)]
pub(crate) fn use_provided_masses(
    _context: &mut Context<'_, '_>,
    masses: Vec<PointMass>,
) -> (Vec<PointMass>, usize) {
    let count = masses.len();
    (masses, count)
}

pub(crate) fn advance_point_masses<K>(context: &mut Context<'_, '_>)
where
    K: FieldKey<Value = Vec<PointMass>, Address = SpatialScale> + 'static,
{
    let settings = context.settings;
    let step_error = context.step_error.clone();
    let orbital_semantics: Arc<Mutex<OrbitalSemantics>> = context.orbital_semantics.clone();
    let scale_zero = SpatialScale::new(0);
    context
        .definition
        .add_scale_system::<K>(scale_zero..=scale_zero, move |context, masses| {
            let Some(current) = masses.read(&context.scale).cloned() else {
                return;
            };
            let result = orbital_semantics
                .lock()
                .map_err(|_| "orbital semantic state lock poisoned".to_string())
                .and_then(|mut semantics| semantics.step(&current, settings));
            match result {
                Ok(next) => masses.write(context.scale, next),
                Err(error) => {
                    if let Ok(mut status) = step_error.lock() { *status = Some(error); }
                }
            }
        });
}
