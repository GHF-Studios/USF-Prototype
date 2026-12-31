//! A base-10 Menger sponge: remove a cell when two or more coordinates are central.
use usf_core::{LocalPosition, Scale};

use crate::geometry::{GeometryDefinition, ShapeDefinition};

pub fn definition() -> GeometryDefinition {
    GeometryDefinition {
        scale: Scale::COARSEST,
        center: LocalPosition::new([0.5; 3]).expect("finite authored position"),
        half_extent: 0.5,
        shape: ShapeDefinition::DecimalMenger {
            central_digits: [4, 5],
        },
    }
}
