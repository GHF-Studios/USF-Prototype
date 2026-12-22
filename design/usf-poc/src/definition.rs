pub(crate) mod gravity;
mod inventory;
pub(crate) use inventory::{GRAVITY_ACCELERATION_ID, MASS_ID, ORBITAL_STATE_ID};

use crate::runtime::{DefinitionContext, SpatialScale};

/// The authored scale carrying the PointMass Phenomena in this gravity POC.
pub(crate) const POINT_MASS_SCALE: SpatialScale = SpatialScale::new(0);

/// Authored gravity content shared by inventory, instantiation, and reset.
pub(crate) struct GravityDefinition {
    pub settings: crate::gravity::GravitySettings,
    pub initial_masses: Vec<crate::gravity::PointMass>,
}

impl Default for GravityDefinition {
    fn default() -> Self {
        Self {
            settings: crate::gravity::GravitySettings::default(),
            initial_masses: crate::gravity::initial_masses(),
        }
    }
}

pub fn define(
    definition: &mut DefinitionContext<'_>,
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<crate::gravity::PointMass>,
    step_error: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    orbital_coordinator: std::sync::Arc<std::sync::Mutex<crate::orbital::OrbitalCoordinator>>,
) {
    definition.set_spatial_scales(POINT_MASS_SCALE..=SpatialScale::new(35));
    crate::composition::register(
        definition,
        settings,
        initial_masses,
        step_error,
        orbital_coordinator,
    );
}

#[cfg(test)]
mod tests;
