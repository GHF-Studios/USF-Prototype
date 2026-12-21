pub(crate) mod gravity;

use crate::runtime::{DefinitionContext, SpatialScale};

pub fn define(
    definition: &mut DefinitionContext<'_>,
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<crate::gravity::PointMass>,
    step_error: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    orbital_semantics: std::sync::Arc<std::sync::Mutex<crate::orbital::OrbitalSemantics>>,
) {
    definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(35));
    crate::composition::register(definition, settings, initial_masses, step_error, orbital_semantics);
}

#[cfg(test)]
mod tests;
