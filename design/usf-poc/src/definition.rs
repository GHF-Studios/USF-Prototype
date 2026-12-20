mod gravity;

pub(super) use crate::gravity::PointMasses;

use usf::{runtime::DefinitionContext, scale::SpatialScale};

pub fn define(definition: &mut DefinitionContext<'_>) {
    definition.set_spatial_scales(SpatialScale::new(0)..=SpatialScale::new(35));
    gravity::register(definition);
}

#[cfg(test)]
mod tests;
