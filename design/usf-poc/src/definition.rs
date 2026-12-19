mod matter;

use usf::{runtime::DefinitionContext, scale::SpatialScale};

pub fn define(definition: &mut DefinitionContext<'_>) {
    let scales = SpatialScale::new(0)..=SpatialScale::new(35);
    definition.set_spatial_scales(scales.clone());
    matter::register(definition, scales);
}

#[cfg(test)]
mod tests;
