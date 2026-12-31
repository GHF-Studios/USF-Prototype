//! One non-radix 3D window into the quaternionic quadratic Mandelbrot set.
use usf_core::{LocalPosition, Scale};

use crate::geometry::{GeometryDefinition, ShapeDefinition};

pub fn definition() -> GeometryDefinition {
    GeometryDefinition {
        scale: Scale::COARSEST,
        center: LocalPosition::new([0.5; 3]).expect("finite authored position"),
        half_extent: 0.5,
        shape: ShapeDefinition::QuaternionMandelbrotSlice {
            // Deliberately independent of the radix-10 scale hierarchy.
            parameter_extent: 3.79,
            // c = i is a simple exactly specified preperiodic boundary point
            // of the complex Mandelbrot set, embedded in this 3D slice.
            parameter_origin: [1.0, 0.0, 0.0, 0.0],
            parameter_axes: [
                [0.0, 0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
            ],
            resolution: 20,
            // Root isosurface level; each decimal address digit adds the
            // orbit iterations needed to resolve its narrower window.
            root_escape_threshold: 4,
        },
    }
}
