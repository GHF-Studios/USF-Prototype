//! A bounded, scale-windowed quaternion Mandelbrot surface.
//!
//! Each chart combines only a few nearby scale windows. Every window starts
//! at an authored scale and follows that scale's descendant address for at
//! most `window_scales - 1` steps. This gives each scale a little finer
//! mathematical detail without evaluating one flattened, full-ladder number.
use std::sync::Arc;

use usf_core::{Scale, ScalePathAddress};

use crate::geometry::{GeometryBounds, GeometryDefinition, ImplicitShape, PreparedImplicitShape};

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
    fn signed_distance(&self, address: &ScalePathAddress, local: [f64; 3]) -> f64 {
        QuaternionMandelbrotChart::new(self, address).signed_distance(local)
    }

    fn prepare_chart<'a>(
        &'a self,
        address: &'a ScalePathAddress,
    ) -> Box<dyn PreparedImplicitShape + 'a> {
        Box::new(QuaternionMandelbrotChart::new(self, address))
    }
}

#[derive(Clone, Copy)]
struct MandelbrotWindow {
    c_origin: [f64; 4],
    c_axes: [[f64; 4]; 3],
    threshold: u32,
    iterations: u32,
}

struct QuaternionMandelbrotChart {
    windows: [MandelbrotWindow; WINDOW_SCALES],
    count: usize,
}

impl QuaternionMandelbrotChart {
    fn new(shape: &QuaternionMandelbrotSlice, address: &ScalePathAddress) -> Self {
        let path = address.path();
        let depth = path.len();
        let first_start = depth.saturating_sub(WINDOW_SCALES - 1);
        let mut windows = [MandelbrotWindow {
            c_origin: [0.0; 4],
            c_axes: [[0.0; 4]; 3],
            threshold: 0,
            iterations: 0,
        }; WINDOW_SCALES];
        let mut count = 0;
        for start_depth in first_start..=depth {
            let age = depth - start_depth;
            let mut bias = [0.0; 3];
            for cell in path[start_depth..].iter().rev() {
                let digits = cell.digits();
                bias = std::array::from_fn(|axis| {
                    f64::from(digits[axis]) / f64::from(Scale::RADIX)
                        + bias[axis] / f64::from(Scale::RADIX)
                });
            }
            let local_factor = 1.0 / f64::from(Scale::RADIX).powi(age as i32);
            let phase = scale_phase(start_depth);
            let mut c_origin = shape.parameter_origin;
            let c_axes = std::array::from_fn(|axis| {
                std::array::from_fn(|component| {
                    shape.parameter_axes[axis][component] * local_factor * shape.parameter_extent
                })
            });
            for axis in 0..3 {
                let centered = (bias[axis] - 0.5) * shape.parameter_extent;
                for component in 0..4 {
                    c_origin[component] += shape.parameter_axes[axis][component] * centered;
                }
            }
            for component in 0..4 {
                c_origin[component] += shape.scale_offset[component] * phase;
            }
            let threshold = BASE_ESCAPE_THRESHOLD + age as u32 * 4;
            windows[count] = MandelbrotWindow {
                c_origin,
                c_axes,
                threshold,
                iterations: threshold + EXTRA_ITERATIONS,
            };
            count += 1;
        }
        Self { windows, count }
    }

    fn window_distance(&self, window: MandelbrotWindow, local: [f64; 3]) -> f64 {
        let c = std::array::from_fn(|component| {
            window.c_origin[component]
                + window.c_axes[0][component] * local[0]
                + window.c_axes[1][component] * local[1]
                + window.c_axes[2][component] * local[2]
        });
        f64::from(window.threshold) - smooth_escape_time(c, window.iterations)
    }
}

impl PreparedImplicitShape for QuaternionMandelbrotChart {
    fn signed_distance(&self, local: [f64; 3]) -> f64 {
        self.windows[..self.count]
            .iter()
            .copied()
            .map(|window| self.window_distance(window, local))
            .fold(f64::INFINITY, f64::min)
    }
}

fn scale_phase(start_depth: usize) -> f64 {
    // A small deterministic authored offset for each of the 71 possible
    // starting scales; multiplication by 37 permutes the 71-slot ladder.
    let slot = (start_depth * 37 + 11) % usize::from(Scale::COUNT);
    slot as f64 / (Scale::COUNT as f64 - 1.0) * 2.0 - 1.0
}

#[inline]
fn smooth_escape_time(c: [f64; 4], max_iterations: u32) -> f64 {
    let mut z = [0.0; 4];
    let mut cycle_checkpoint = z;
    let mut cycle_power = 1_u32;
    let mut cycle_length = 0_u32;
    for iteration in 0..max_iterations {
        z = quaternion_square(z);
        for component in 0..4 {
            z[component] += c[component];
        }
        let magnitude_squared = z[0] * z[0] + z[1] * z[1] + z[2] * z[2] + z[3] * z[3];
        if magnitude_squared > 256.0 {
            // `ln(ln(sqrt(r²))) / ln(2)` is exactly
            // `log2(0.5 * ln(r²))`; avoid the square root and one logarithm
            // in the escape-time estimate.
            let smooth = f64::from(iteration + 1) - (0.5 * magnitude_squared.ln()).log2();
            return smooth.max(0.0);
        }
        // The orbit is deterministic. If it repeats an exact floating-point
        // state, it can never escape later, so return the same bounded result
        // as exhausting the iteration budget without spending the remaining
        // iterations on this interior sample.
        if z == cycle_checkpoint {
            return f64::from(max_iterations + 1);
        }
        cycle_length += 1;
        if cycle_length == cycle_power {
            cycle_checkpoint = z;
            cycle_power = cycle_power.saturating_mul(2);
            cycle_length = 0;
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
