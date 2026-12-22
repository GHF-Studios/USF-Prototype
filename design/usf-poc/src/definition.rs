pub(crate) mod gravity;
mod inventory;
pub(crate) use inventory::{GRAVITY_ACCELERATION_ID, MASS_ID};

use crate::gravity_poc_phenomenon_integration::point_mass_phenomenon;
use crate::phenomena::PointMassPhenomenon;
use crate::runtime::{DefinitionContext, SpatialScale};

/// The authored scale carrying the PointMass Phenomena in this gravity POC.
pub(crate) const POINT_MASS_SCALE: SpatialScale = SpatialScale::new(0);

/// Authored gravity content shared by inventory, instantiation, and reset.
#[derive(Clone, Debug, PartialEq)]
pub struct GravityDefinition {
    pub settings: crate::gravity::GravitySettings,
    pub initial_masses: Vec<PointMassPhenomenon>,
}

impl GravityDefinition {
    pub fn new(
        settings: crate::gravity::GravitySettings,
        initial_masses: Vec<PointMassPhenomenon>,
    ) -> Self {
        Self {
            settings,
            initial_masses,
        }
    }
}

impl Default for GravityDefinition {
    fn default() -> Self {
        Self {
            settings: crate::gravity::GravitySettings::default(),
            initial_masses: crate::gravity::initial_masses()
                .into_iter()
                .map(point_mass_phenomenon)
                .collect(),
        }
    }
}

pub fn define(
    definition: &mut DefinitionContext<'_>,
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
) {
    definition.set_spatial_scales(POINT_MASS_SCALE..=SpatialScale::new(35));
    crate::composition::register(definition, settings, initial_masses);
}

#[cfg(test)]
mod tests;
