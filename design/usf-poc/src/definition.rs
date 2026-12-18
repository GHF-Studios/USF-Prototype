use usf::{
    domain::PerScale,
    field::{Field, FieldKey},
    runtime::{ScaleContext, UniverseBuilder},
    scale::SpatialScale,
};

struct MatterMass;

impl FieldKey for MatterMass {
    type Value = f64;
    type Domain = PerScale;
}

pub fn define(universe: &mut UniverseBuilder<'_>) {
    let scales = SpatialScale::new(0)..=SpatialScale::new(35);
    universe.set_scales(scales.clone());
    let mass_field_handle = universe.add_field::<MatterMass>();
    universe.add_system(scales, &mass_field_handle, generate_context);
}

fn generate_context(ctx: &ScaleContext, mass: &mut Field<MatterMass>) {
    if mass.read(ctx.scale).is_some() {
        return;
    }
    let value = match ctx.parent_scale {
        None => 1.0,
        Some(parent) => match mass.read(parent) {
            Some(value) => *value,
            None => return,
        },
    };
    mass.write(ctx.scale, value);
    println!("Scale {:+} initialized: {} kg", ctx.scale.index(), value);
}

#[cfg(test)]
mod tests;
