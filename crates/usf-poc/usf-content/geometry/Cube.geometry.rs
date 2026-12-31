//! The featureless cube's authored geometry, independent of Phenomenon identity.
use usf_core::{LocalPosition, Scale};

use crate::geometry::CubeGeometry;

pub fn definition() -> CubeGeometry {
    CubeGeometry {
        scale: Scale::COARSEST,
        center: LocalPosition::new([0.5; 3]).expect("finite authored position"),
        half_extent: 0.5,
    }
}
