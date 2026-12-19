use std::ops::RangeInclusive;
use usf::{
    domain::PerScale,
    field::{Field, FieldKey},
    runtime::{DefinitionContext, ScaleContext},
    scale::SpatialScale,
};

pub(super) struct MassSummaryKg;

impl FieldKey for MassSummaryKg {
    type Value = f64;
    type Domain = PerScale;
}

pub(super) fn register(
    definition: &mut DefinitionContext<'_>,
    scales: RangeInclusive<SpatialScale>,
) {
    let mass_field_handle = definition.add_field::<MassSummaryKg>();
    definition.add_scale_system(scales, &mass_field_handle, initialize_mass_summary);
}

pub(super) fn initialize_mass_summary(ctx: &ScaleContext, mass: &mut Field<MassSummaryKg>) {
    if mass.read(ctx.scale).is_some() {
        return;
    }
    let value = match ctx.coarser_scale {
        None => 1.0,
        Some(coarser) => match mass.read(coarser) {
            Some(value) => *value,
            None => return,
        },
    };
    mass.write(ctx.scale, value);
    println!("Scale {:+} mass summary initialized: {} kg", ctx.scale.index(), value);
}
