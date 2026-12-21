pub(crate) mod gravity;
mod inventory;
pub(crate) use inventory::{GRAVITY_ACCELERATION_ID, ORBITAL_STATE_ID, POINT_MASSES_ID};

use crate::runtime::{DefinitionContext, SpatialScale};

/// Authored gravity content shared by inventory, instantiation, and reset.
pub(crate) struct GravityDefinition {
    pub settings: crate::gravity::GravitySettings,
    pub initial_masses: Vec<crate::gravity::PointMass>,
    pub phenomena: Vec<crate::phenomena::Phenomenon>,
}

impl Default for GravityDefinition {
    fn default() -> Self {
        Self {
            settings: crate::gravity::GravitySettings::default(),
            initial_masses: crate::gravity::initial_masses(),
            phenomena: crate::phenomena::initial_hierarchy(),
        }
    }
}

pub fn define(
    definition: &mut DefinitionContext<'_>,
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<crate::gravity::PointMass>,
    step_error: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    orbital_classifier: std::sync::Arc<std::sync::Mutex<crate::orbital::OrbitalClassifier>>,
) {
    definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(35));
    crate::composition::register(
        definition,
        settings,
        initial_masses,
        step_error,
        orbital_classifier,
    );
}

#[cfg(test)]
mod tests;
