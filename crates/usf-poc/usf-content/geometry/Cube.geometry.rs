//! One unit box described by reusable addressed geometry data.
use std::sync::Arc;

use crate::geometry::{GeometryBounds, GeometryDefinition, RootCellBox};
use usf_core::Scale;

pub fn definition() -> GeometryDefinition {
    definition_with_bounds([0.425; 3], [0.625; 3])
}

/// Construct the shared box evaluator with scenario-authored local bounds.
pub fn definition_with_bounds(min: [f64; 3], max: [f64; 3]) -> GeometryDefinition {
    let center = std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5);
    let half_extent = std::array::from_fn(|axis| (max[axis] - min[axis]) * 0.5);
    GeometryDefinition::implicit(
        Scale::COARSEST,
        GeometryBounds { min, max },
        Arc::new(RootCellBox {
            root_cell: [0; 3],
            center,
            half_extent,
        }),
        10,
    )
}
