mod gravity;

use usf::{runtime::DefinitionContext, scale::SpatialScale};

pub fn define(
    definition: &mut DefinitionContext<'_>,
    settings: crate::gravity::GravitySettings,
    initial_masses: [crate::gravity::PointMass; 2],
) {
    definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(35));
    gravity::register(definition, settings, initial_masses);
}

#[cfg(test)]
mod tests;
