pub(crate) mod gravity;

use usf::{runtime::DefinitionContext, scale::SpatialScale};

pub fn define(
    definition: &mut DefinitionContext<'_>,
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<crate::gravity::PointMass>,
    step_error: std::sync::Arc<std::sync::Mutex<Option<crate::gravity::GravityError>>>,
) {
    definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(35));
    crate::composition::register(definition, settings, initial_masses, step_error);
}

#[cfg(test)]
mod tests;
