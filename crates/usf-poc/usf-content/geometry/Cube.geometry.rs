//! The featureless cube's authored geometry, independent of Phenomenon identity.
use usf_core::{LocalPosition, Scale};

use crate::geometry::{GeometryDefinition, ShapeDefinition};

pub fn definition() -> GeometryDefinition {
    GeometryDefinition {
        scale: Scale::COARSEST,
        center: LocalPosition::new([0.5; 3]).expect("finite authored position"),
        half_extent: 0.5,
        shape: ShapeDefinition::Cube,
    }
}
