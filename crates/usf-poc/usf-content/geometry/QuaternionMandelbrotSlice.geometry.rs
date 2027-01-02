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

    fn surface_may_intersect_chart_bounds(
        &self,
        address: &ScalePathAddress,
        bounds: [[f64; 3]; 2],
    ) -> bool {
        let chart = QuaternionMandelbrotChart::new(self, address);
        chart_surface_may_intersect_bounds(&chart, bounds)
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChartSign {
    Negative,
    Positive,
    Unknown,
}

fn split_bounds(bounds: [[f64; 3]; 2]) -> impl Iterator<Item = [[f64; 3]; 2]> {
    (0..8).map(move |child| {
        let child = [child & 1, child >> 1 & 1, child >> 2 & 1];
        let middle: [f64; 3] =
            std::array::from_fn(|axis| (bounds[0][axis] + bounds[1][axis]) * 0.5);
        [
            std::array::from_fn(|axis| {
                if child[axis] == 0 {
                    bounds[0][axis]
                } else {
                    middle[axis]
                }
            }),
            std::array::from_fn(|axis| {
                if child[axis] == 0 {
                    middle[axis]
                } else {
                    bounds[1][axis]
                }
            }),
        ]
    })
}

fn chart_surface_may_intersect_bounds(
    chart: &QuaternionMandelbrotChart,
    bounds: [[f64; 3]; 2],
) -> bool {
    const BOUNDS_SUBDIVISIONS: usize = 4;
    const UNCERTAIN_REFINEMENT_DEPTH: usize = 3;
    let mut common_sign = None;
    for region in 0..BOUNDS_SUBDIVISIONS.pow(3) {
        let cell = [
            region % BOUNDS_SUBDIVISIONS,
            region / BOUNDS_SUBDIVISIONS % BOUNDS_SUBDIVISIONS,
            region / BOUNDS_SUBDIVISIONS.pow(2),
        ];
        let sub_bounds = [
            std::array::from_fn(|axis| {
                bounds[0][axis]
                    + (bounds[1][axis] - bounds[0][axis]) * cell[axis] as f64
                        / BOUNDS_SUBDIVISIONS as f64
            }),
            std::array::from_fn(|axis| {
                bounds[0][axis]
                    + (bounds[1][axis] - bounds[0][axis]) * (cell[axis] + 1) as f64
                        / BOUNDS_SUBDIVISIONS as f64
            }),
        ];
        let mut pending = vec![(sub_bounds, UNCERTAIN_REFINEMENT_DEPTH)];
        while let Some((region_bounds, depth)) = pending.pop() {
            match chart.sign_in_bounds(region_bounds) {
                ChartSign::Unknown if depth > 0 => {
                    pending.extend(split_bounds(region_bounds).map(|child| (child, depth - 1)));
                }
                ChartSign::Unknown => return true,
                sign if common_sign.is_some_and(|common| common != sign) => return true,
                sign => common_sign = Some(sign),
            }
        }
    }
    common_sign.is_none_or(|sign| sign == ChartSign::Unknown)
}

#[derive(Clone, Copy)]
struct Interval {
    lower: f64,
    upper: f64,
}

impl Interval {
    fn point(value: f64) -> Self {
        Self {
            lower: value,
            upper: value,
        }
    }

    fn add(self, other: Self) -> Self {
        Self {
            lower: (self.lower + other.lower).next_down(),
            upper: (self.upper + other.upper).next_up(),
        }
    }

    fn subtract(self, other: Self) -> Self {
        Self {
            lower: (self.lower - other.upper).next_down(),
            upper: (self.upper - other.lower).next_up(),
        }
    }

    fn multiply(self, other: Self) -> Self {
        let products = [
            self.lower * other.lower,
            self.lower * other.upper,
            self.upper * other.lower,
            self.upper * other.upper,
        ];
        if products.iter().any(|product| !product.is_finite()) {
            return Self {
                lower: f64::NEG_INFINITY,
                upper: f64::INFINITY,
            };
        }
        let lower = products.iter().copied().fold(f64::INFINITY, f64::min);
        let upper = products.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Self {
            lower: lower.next_down(),
            upper: upper.next_up(),
        }
    }

    fn square(self) -> Self {
        let low = if self.lower <= 0.0 && self.upper >= 0.0 {
            0.0
        } else {
            (self.lower * self.lower)
                .min(self.upper * self.upper)
                .next_down()
        };
        let high = (self.lower * self.lower)
            .max(self.upper * self.upper)
            .next_up();
        Self {
            lower: low,
            upper: high,
        }
    }

    fn finite(self) -> bool {
        self.lower.is_finite() && self.upper.is_finite()
    }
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

    fn sign_in_bounds(&self, bounds: [[f64; 3]; 2]) -> ChartSign {
        let mut all_positive = true;
        for window in self.windows[..self.count].iter().copied() {
            match window_sign_in_bounds(window, bounds) {
                ChartSign::Negative => return ChartSign::Negative,
                ChartSign::Positive => {}
                ChartSign::Unknown => all_positive = false,
            }
        }
        if all_positive {
            ChartSign::Positive
        } else {
            ChartSign::Unknown
        }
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

fn window_sign_in_bounds(window: MandelbrotWindow, bounds: [[f64; 3]; 2]) -> ChartSign {
    let local = std::array::from_fn::<_, 3, _>(|axis| Interval {
        lower: bounds[0][axis],
        upper: bounds[1][axis],
    });
    let parameter = std::array::from_fn::<_, 4, _>(|component| {
        (0..3).fold(
            Interval::point(window.c_origin[component]),
            |value, axis| {
                value.add(Interval::point(window.c_axes[axis][component]).multiply(local[axis]))
            },
        )
    });
    if parameter.iter().any(|range| !range.finite()) {
        return ChartSign::Unknown;
    }

    let mut z = [Interval::point(0.0); 4];
    for iteration in 0..window.iterations {
        let squared = [
            z[0].square()
                .subtract(z[1].square())
                .subtract(z[2].square())
                .subtract(z[3].square()),
            z[0].multiply(z[1]).multiply(Interval::point(2.0)),
            z[0].multiply(z[2]).multiply(Interval::point(2.0)),
            z[0].multiply(z[3]).multiply(Interval::point(2.0)),
        ];
        z = std::array::from_fn(|component| squared[component].add(parameter[component]));
        if z.iter().any(|range| !range.finite()) {
            return ChartSign::Unknown;
        }
        let magnitude_squared = z
            .iter()
            .copied()
            .map(Interval::square)
            .fold(Interval::point(0.0), Interval::add);
        if !magnitude_squared.finite() {
            return ChartSign::Unknown;
        }
        if magnitude_squared.upper <= 256.0 {
            continue;
        }
        if magnitude_squared.lower <= 256.0 {
            return ChartSign::Unknown;
        }

        let smooth_lower = (f64::from(iteration + 1) - (0.5 * magnitude_squared.upper.ln()).log2())
            .max(0.0)
            .next_down();
        let smooth_upper = (f64::from(iteration + 1) - (0.5 * magnitude_squared.lower.ln()).log2())
            .max(0.0)
            .next_up();
        let distance_lower = (f64::from(window.threshold) - smooth_upper).next_down();
        let distance_upper = (f64::from(window.threshold) - smooth_lower).next_up();
        // Keep a practical margin around libm's ln/log2 results before using
        // them to cull geometry; unresolved values remain on the safe path.
        const SIGN_MARGIN: f64 = 1.0e-10;
        if distance_lower > SIGN_MARGIN {
            return ChartSign::Positive;
        }
        if distance_upper < -SIGN_MARGIN {
            return ChartSign::Negative;
        }
        return ChartSign::Unknown;
    }

    // The sample evaluator returns `iterations + 1` for every non-escaping
    // orbit, so this window is strictly negative throughout the whole region.
    ChartSign::Negative
}

impl PreparedImplicitShape for QuaternionMandelbrotChart {
    fn signed_distance(&self, local: [f64; 3]) -> f64 {
        self.windows[..self.count]
            .iter()
            .copied()
            .map(|window| self.window_distance(window, local))
            .fold(f64::INFINITY, f64::min)
    }

    fn surface_may_intersect_bounds(&self, bounds: [[f64; 3]; 2]) -> Option<bool> {
        Some(self.sign_in_bounds(bounds) == ChartSign::Unknown)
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
