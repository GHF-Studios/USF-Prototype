//! A bounded, scale-windowed quaternion Mandelbrot surface.
//!
//! Each chart combines only a few nearby scale windows. Every window starts
//! at an authored scale and follows that scale's descendant address for at
//! most `window_scales - 1` steps. This gives each scale a little finer
//! mathematical detail without evaluating one flattened, full-ladder number.
use std::sync::Arc;

use usf_core::{AddressedPosition, Scale, ScalePathAddress};

use crate::geometry::{GeometryBounds, GeometryDefinition, ImplicitShape, LocalImplicitShape};

const WINDOW_SCALES: usize = 3;
const BASE_ESCAPE_THRESHOLD: u32 = 12;
const EXTRA_ITERATIONS: u32 = 8;

/// Authored parameters for one 3D slice through quaternion parameter space.
/// The shape is intentionally a bounded local-scale construction rather than
/// a claim of one globally evaluated, infinite-precision Mandelbrot set.
#[derive(Clone, Debug)]
pub struct QuaternionMandelbrotSlice {
    pub parameter_origin: [f64; 4],
    pub parameter_axes: [[f64; 4]; 3],
    pub parameter_extent: f64,
    /// Scale-dependent translations that give each starting scale a distinct
    /// nearby window in parameter space.
    pub scale_offset: [f64; 4],
    pub samples_per_axis: usize,
}

impl Default for QuaternionMandelbrotSlice {
    fn default() -> Self {
        Self {
            parameter_origin: [-1.85, -1.85, -1.85, 0.0],
            parameter_axes: [
                [3.7, 0.0, 0.0, 0.0],
                [0.0, 3.7, 0.0, 0.0],
                [0.0, 0.0, 3.7, 0.0],
            ],
            parameter_extent: 1.0,
            scale_offset: [0.31, -0.23, 0.17, 0.0],
            samples_per_axis: 12,
        }
    }
}

pub fn definition() -> GeometryDefinition {
    let shape = QuaternionMandelbrotSlice::default();
    GeometryDefinition::implicit(
        Scale::COARSEST,
        GeometryBounds {
            min: [0.0; 3],
            max: [1.0; 3],
        },
        Arc::new(shape.clone()),
        shape.samples_per_axis,
    )
}

impl ImplicitShape for QuaternionMandelbrotSlice {
    fn signed_distance(&self, at: &AddressedPosition) -> f64 {
        self.prepare_chart(at.address())
            .signed_distance(at.local().coordinates())
    }

    fn prepare_chart<'a>(&'a self, address: &ScalePathAddress) -> Box<dyn LocalImplicitShape + 'a> {
        let depth = address.path().len();
        let first_start = depth.saturating_sub(WINDOW_SCALES - 1);
        let windows = (first_start..=depth)
            .map(|start_depth| MandelbrotWindow {
                path_suffix: address.path()[start_depth..].to_vec(),
                age: depth - start_depth,
                scale_phase: scale_phase(start_depth),
            })
            .collect();

        Box::new(PreparedMandelbrotSlice {
            shape: self,
            windows,
        })
    }
}

#[derive(Clone, Debug)]
struct MandelbrotWindow {
    path_suffix: Vec<usf_core::ChildCell>,
    age: usize,
    scale_phase: f64,
}

#[derive(Debug)]
struct PreparedMandelbrotSlice<'a> {
    shape: &'a QuaternionMandelbrotSlice,
    windows: Vec<MandelbrotWindow>,
}

impl LocalImplicitShape for PreparedMandelbrotSlice<'_> {
    fn signed_distance(&self, local: [f64; 3]) -> f64 {
        self.windows
            .iter()
            .map(|window| self.window_distance(window, local))
            // The authored windows are overlapping candidate regions of the
            // same visual shape, so their signed fields compose as a union.
            .fold(f64::INFINITY, f64::min)
    }
}

impl PreparedMandelbrotSlice<'_> {
    fn window_distance(&self, window: &MandelbrotWindow, local: [f64; 3]) -> f64 {
        // Rebase only through this window's short address suffix. This is
        // deliberately bounded by WINDOW_SCALES and never forms a global pos.
        let mut at_start = local;
        for cell in window.path_suffix.iter().rev() {
            let digits = cell.digits();
            at_start = std::array::from_fn(|axis| {
                f64::from(digits[axis]) / f64::from(Scale::RADIX)
                    + at_start[axis] / f64::from(Scale::RADIX)
            });
        }

        let mut c = self.shape.parameter_origin;
        for axis in 0..3 {
            let centered = (at_start[axis] - 0.5) * self.shape.parameter_extent;
            for component in 0..4 {
                c[component] += self.shape.parameter_axes[axis][component] * centered;
            }
        }
        for component in 0..4 {
            c[component] += self.shape.scale_offset[component] * window.scale_phase;
        }

        let threshold = BASE_ESCAPE_THRESHOLD + window.age as u32 * 4;
        let iterations = threshold + EXTRA_ITERATIONS;
        threshold as f64 - smooth_escape_time(c, iterations)
    }
}

fn scale_phase(start_depth: usize) -> f64 {
    // A small deterministic authored offset for each of the 71 possible
    // starting scales; multiplication by 37 permutes the 71-slot ladder.
    let slot = (start_depth * 37 + 11) % usize::from(Scale::COUNT);
    slot as f64 / (Scale::COUNT as f64 - 1.0) * 2.0 - 1.0
}

fn smooth_escape_time(c: [f64; 4], max_iterations: u32) -> f64 {
    let mut z = [0.0; 4];
    for iteration in 0..max_iterations {
        z = quaternion_square(z);
        for component in 0..4 {
            z[component] += c[component];
        }
        let magnitude_squared = z.iter().map(|component| component * component).sum::<f64>();
        if magnitude_squared > 256.0 {
            let magnitude = magnitude_squared.sqrt();
            let smooth = f64::from(iteration + 1) - (magnitude.ln().ln() / std::f64::consts::LN_2);
            return smooth.max(0.0);
        }
    }
    f64::from(max_iterations + 1)
}

fn quaternion_square([w, x, y, z]: [f64; 4]) -> [f64; 4] {
    [
        w * w - x * x - y * y - z * z,
        2.0 * w * x,
        2.0 * w * y,
        2.0 * w * z,
    ]
}
