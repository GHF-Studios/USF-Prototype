//! Scale-local geometry definitions and indexed surface extraction.
use std::{collections::HashMap, sync::Arc};

use num_bigint::BigInt;
use num_traits::ToPrimitive;
use usf_core::{LocalPosition, Scale, ScalePathAddress};
use usf_ecs::Component;

const RADIX: usize = Scale::RADIX as usize;
const FIXED_DECIMAL_PLACES: u32 = 90;

/// Authored shape choice and its local placement. Shape algorithms stay in the
/// POC engine; content selects and parameterizes them.
#[derive(Clone, Debug)]
pub struct GeometryDefinition {
    pub scale: Scale,
    pub center: LocalPosition,
    pub half_extent: f64,
    pub shape: ShapeDefinition,
}

#[derive(Clone, Debug)]
pub enum ShapeDefinition {
    Cube,
    /// A 3D affine slice of the quaternionic quadratic Mandelbrot set. The
    /// address path chooses a nested parameter-space window in one global set.
    QuaternionMandelbrotSlice {
        parameter_extent: f64,
        parameter_origin: [f64; 4],
        parameter_axes: [[f64; 4]; 3],
        resolution: u8,
        root_escape_threshold: u16,
    },
}

/// Axis-aligned local bounding envelope. A procedural shape may have holes
/// inside this envelope; it is not a claim that every point is occupied.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct GeometryBounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl GeometryBounds {
    pub fn contains(self, position: LocalPosition) -> bool {
        let p = position.coordinates();
        (0..3).all(|axis| self.min[axis] <= p[axis] && p[axis] < self.max[axis])
    }

    pub fn center(self) -> [f64; 3] {
        std::array::from_fn(|axis| (self.min[axis] + self.max[axis]) * 0.5)
    }

    pub fn half_extent(self) -> [f64; 3] {
        std::array::from_fn(|axis| (self.max[axis] - self.min[axis]) * 0.5)
    }
}

impl GeometryDefinition {
    pub(crate) fn bounds(&self) -> Option<GeometryBounds> {
        if !self.half_extent.is_finite() || self.half_extent <= 0.0 {
            return None;
        }
        if let ShapeDefinition::QuaternionMandelbrotSlice {
            parameter_extent,
            parameter_origin,
            parameter_axes,
            resolution,
            root_escape_threshold,
        } = &self.shape
        {
            if !parameter_extent.is_finite()
                || *parameter_extent <= 0.0
                || !parameter_origin.iter().all(|value| value.is_finite())
                || !parameter_axes
                    .iter()
                    .flatten()
                    .all(|value| value.is_finite())
                || *resolution < 4
                || *root_escape_threshold == 0
            {
                return None;
            }
        }
        let center = self.center.coordinates();
        let bounds = GeometryBounds {
            min: center.map(|p| p - self.half_extent),
            max: center.map(|p| p + self.half_extent),
        };
        (0..3)
            .all(|axis| {
                bounds.min[axis].is_finite()
                    && bounds.max[axis].is_finite()
                    && bounds.min[axis] < bounds.max[axis]
            })
            .then_some(bounds)
    }

    pub(crate) fn mesh(&self, address: &ScalePathAddress, bounds: GeometryBounds) -> SurfaceMesh {
        match &self.shape {
            ShapeDefinition::Cube => SurfaceMesh::cuboid(bounds),
            ShapeDefinition::QuaternionMandelbrotSlice {
                parameter_extent,
                parameter_origin,
                parameter_axes,
                resolution,
                root_escape_threshold,
            } => SurfaceMesh::quaternion_mandelbrot_slice(
                bounds,
                address,
                *parameter_extent,
                *parameter_origin,
                *parameter_axes,
                usize::from(*resolution),
                *root_escape_threshold,
            ),
        }
    }
}

/// Indexed triangle surface consumed by Core observations and the generic UI.
/// Empty vertex colors mean the renderer's default surface color.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct SurfaceMesh {
    pub vertices: Arc<[[f64; 3]]>,
    pub triangles: Arc<[[u32; 3]]>,
    pub vertex_colors: Arc<[[u8; 4]]>,
}

#[derive(Default)]
struct SurfaceMeshBuilder {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    vertex_colors: Vec<[u8; 4]>,
}

impl SurfaceMeshBuilder {
    fn finish(self) -> SurfaceMesh {
        SurfaceMesh {
            vertices: Arc::from(self.vertices),
            triangles: Arc::from(self.triangles),
            vertex_colors: Arc::from(self.vertex_colors),
        }
    }
}

impl SurfaceMesh {
    fn cuboid(bounds: GeometryBounds) -> Self {
        let [x0, y0, z0] = bounds.min;
        let [x1, y1, z1] = bounds.max;
        let mut mesh = SurfaceMeshBuilder::default();
        mesh.quad(
            [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
            None,
        );
        mesh.quad(
            [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
            None,
        );
        mesh.quad(
            [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
            None,
        );
        mesh.quad(
            [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
            None,
        );
        mesh.quad(
            [[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]],
            None,
        );
        mesh.quad(
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            None,
        );
        mesh.finish()
    }

    fn quaternion_mandelbrot_slice(
        bounds: GeometryBounds,
        address: &ScalePathAddress,
        parameter_extent: f64,
        parameter_origin: [f64; 4],
        parameter_axes: [[f64; 4]; 3],
        resolution: usize,
        root_escape_threshold: u16,
    ) -> Self {
        let unit = decimal_unit();
        let window = AddressedParameterWindow::new(
            address,
            &unit,
            parameter_extent,
            parameter_origin,
            parameter_axes,
        );
        // A decimal zoom needs about log2(10) additional quadratic iterations
        // per address digit to resolve the same neighborhood of the boundary.
        // The former 2.5-per-digit budget fell behind that orbit growth: deep
        // charts classified every sample on the same side of the isosurface.
        let depth = address.path().len() as u16;
        let detail_threshold = root_escape_threshold.saturating_add(decimal_zoom_iterations(depth));
        let color_iterations = root_escape_threshold
            .saturating_add(decimal_zoom_iterations((Scale::COUNT - 1) as u16))
            .saturating_add(16);
        let resolution = resolution.clamp(4, 32);
        let window = window.with_reference_orbit(color_iterations);
        let grid_size = resolution + 1;
        let mut samples = Vec::with_capacity(grid_size * grid_size * grid_size);
        for x in 0..=resolution {
            for y in 0..=resolution {
                for z in 0..=resolution {
                    let local = std::array::from_fn(|axis| {
                        bounds.min[axis]
                            + (bounds.max[axis] - bounds.min[axis]) * [x, y, z][axis] as f64
                                / resolution as f64
                    });
                    samples.push(window.sample(local));
                }
            }
        }

        let threshold = detail_threshold as f64;
        let tetrahedra = [
            [0, 5, 1, 6],
            [0, 1, 2, 6],
            [0, 2, 3, 6],
            [0, 3, 7, 6],
            [0, 7, 4, 6],
            [0, 4, 5, 6],
        ];
        let cube_corners = [
            [0, 0, 0],
            [1, 0, 0],
            [1, 1, 0],
            [0, 1, 0],
            [0, 0, 1],
            [1, 0, 1],
            [1, 1, 1],
            [0, 1, 1],
        ];
        let mut mesh = SurfaceMeshBuilder::default();
        let mut vertex_indices = HashMap::new();
        let quantization = bounds
            .half_extent()
            .into_iter()
            .fold(0.0_f64, f64::max)
            .max(f64::MIN_POSITIVE)
            / 1.0e12;
        for x in 0..resolution {
            for y in 0..resolution {
                for z in 0..resolution {
                    let corners = cube_corners.map(|offset| {
                        let cell = [x + offset[0], y + offset[1], z + offset[2]];
                        let position = std::array::from_fn(|axis| {
                            bounds.min[axis]
                                + (bounds.max[axis] - bounds.min[axis]) * cell[axis] as f64
                                    / resolution as f64
                        });
                        (position, samples[index(cell, grid_size)])
                    });
                    for tetrahedron in tetrahedra {
                        let tetra = tetrahedron.map(|corner| corners[corner]);
                        mesh.polygonize_tetrahedron(
                            tetra,
                            threshold,
                            bounds,
                            quantization,
                            &mut vertex_indices,
                        );
                    }
                }
            }
        }
        mesh.finish()
    }
}

impl SurfaceMeshBuilder {
    fn polygonize_tetrahedron(
        &mut self,
        tetrahedron: [([f64; 3], FractalSample); 4],
        threshold: f64,
        bounds: GeometryBounds,
        quantization: f64,
        vertex_indices: &mut HashMap<[i64; 3], u32>,
    ) {
        let mut inside = [0; 4];
        let mut outside = [0; 4];
        let (mut inside_count, mut outside_count) = (0, 0);
        for (index, (_, sample)) in tetrahedron.iter().enumerate() {
            if sample.escape >= threshold {
                inside[inside_count] = index;
                inside_count += 1;
            } else {
                outside[outside_count] = index;
                outside_count += 1;
            }
        }
        match inside_count {
            0 | 4 => {}
            1 => {
                let center = inside[0];
                self.triangle(
                    [
                        interpolate_surface_vertex(
                            tetrahedron[center],
                            tetrahedron[outside[0]],
                            threshold,
                        ),
                        interpolate_surface_vertex(
                            tetrahedron[center],
                            tetrahedron[outside[1]],
                            threshold,
                        ),
                        interpolate_surface_vertex(
                            tetrahedron[center],
                            tetrahedron[outside[2]],
                            threshold,
                        ),
                    ],
                    bounds,
                    quantization,
                    vertex_indices,
                );
            }
            3 => {
                let center = outside[0];
                self.triangle(
                    [
                        interpolate_surface_vertex(
                            tetrahedron[center],
                            tetrahedron[inside[0]],
                            threshold,
                        ),
                        interpolate_surface_vertex(
                            tetrahedron[center],
                            tetrahedron[inside[2]],
                            threshold,
                        ),
                        interpolate_surface_vertex(
                            tetrahedron[center],
                            tetrahedron[inside[1]],
                            threshold,
                        ),
                    ],
                    bounds,
                    quantization,
                    vertex_indices,
                );
            }
            2 => {
                debug_assert_eq!(outside_count, 2);
                let [a, b] = [inside[0], inside[1]];
                let [c, d] = [outside[0], outside[1]];
                let ac = interpolate_surface_vertex(tetrahedron[a], tetrahedron[c], threshold);
                let ad = interpolate_surface_vertex(tetrahedron[a], tetrahedron[d], threshold);
                let bc = interpolate_surface_vertex(tetrahedron[b], tetrahedron[c], threshold);
                let bd = interpolate_surface_vertex(tetrahedron[b], tetrahedron[d], threshold);
                self.triangle([ac, ad, bc], bounds, quantization, vertex_indices);
                self.triangle([ad, bd, bc], bounds, quantization, vertex_indices);
            }
            _ => unreachable!(),
        }
    }

    fn quad(&mut self, corners: [[f64; 3]; 4], color: Option<[u8; 4]>) {
        let base = u32::try_from(self.vertices.len()).expect("mesh vertex count fits u32");
        self.vertices.extend(corners);
        if let Some(color) = color {
            self.vertex_colors.extend([color; 4]);
        }
        self.triangles
            .extend([[base, base + 1, base + 2], [base, base + 2, base + 3]]);
    }

    fn triangle(
        &mut self,
        vertices: [SurfaceVertex; 3],
        bounds: GeometryBounds,
        quantization: f64,
        vertex_indices: &mut HashMap<[i64; 3], u32>,
    ) {
        let triangle = vertices.map(|vertex| {
            let key = std::array::from_fn(|axis| {
                ((vertex.position[axis] - bounds.min[axis]) / quantization).round() as i64
            });
            *vertex_indices.entry(key).or_insert_with(|| {
                let index = u32::try_from(self.vertices.len()).expect("mesh vertex count fits u32");
                self.vertices.push(vertex.position);
                self.vertex_colors.push(vertex.color);
                index
            })
        });
        self.triangles.push(triangle);
    }
}

fn decimal_zoom_iterations(depth: u16) -> u16 {
    (f64::from(depth) * 10.0_f64.log2()).ceil() as u16
}

fn interpolate_surface_vertex(
    left: ([f64; 3], FractalSample),
    right: ([f64; 3], FractalSample),
    threshold: f64,
) -> SurfaceVertex {
    let span = right.1.escape - left.1.escape;
    let fraction = if span.abs() < f64::EPSILON {
        0.5
    } else {
        ((threshold - left.1.escape) / span).clamp(0.0, 1.0)
    };
    SurfaceVertex {
        position: std::array::from_fn(|axis| {
            left.0[axis] + (right.0[axis] - left.0[axis]) * fraction
        }),
        color: std::array::from_fn(|channel| {
            (f64::from(left.1.color[channel])
                + (f64::from(right.1.color[channel]) - f64::from(left.1.color[channel])) * fraction)
                .round() as u8
        }),
    }
}

#[derive(Clone, Copy)]
struct FractalSample {
    escape: f64,
    color: [u8; 4],
}

#[derive(Clone, Copy)]
struct SurfaceVertex {
    position: [f64; 3],
    color: [u8; 4],
}

struct AddressedParameterWindow {
    origin: [f64; 4],
    axes: [[f64; 4]; 3],
    center_offset: [f64; 3],
    local_factor: f64,
    extent: f64,
    reference_orbit: Vec<[f64; 4]>,
}

impl AddressedParameterWindow {
    fn new(
        address: &ScalePathAddress,
        unit: &BigInt,
        extent: f64,
        origin: [f64; 4],
        axes: [[f64; 4]; 3],
    ) -> Self {
        let mut prefix = [BigInt::from(0u8), BigInt::from(0u8), BigInt::from(0u8)];
        for cell in address.path() {
            for (axis, digit) in cell.digits().into_iter().enumerate() {
                prefix[axis] = &prefix[axis] * RADIX + digit;
            }
        }
        let divisor = BigInt::from(RADIX).pow(address.path().len() as u32);
        let center_offset = std::array::from_fn(|axis| {
            let fixed: BigInt = (&prefix[axis] * unit) / &divisor - unit / 2u8;
            fixed.to_f64().unwrap_or(0.0) / unit.to_f64().unwrap_or(1.0)
        });
        Self {
            origin,
            axes,
            center_offset,
            local_factor: 10.0_f64.powi(-(address.path().len() as i32)),
            extent,
            reference_orbit: Vec::new(),
        }
    }

    fn with_reference_orbit(mut self, iterations: u16) -> Self {
        let mut point = [0.0; 4];
        self.reference_orbit.reserve(usize::from(iterations) + 1);
        self.reference_orbit.push(point);
        for _ in 0..iterations {
            point = add(quaternion_square(point), self.origin);
            self.reference_orbit.push(point);
        }
        self
    }

    fn sample(&self, local: [f64; 3]) -> FractalSample {
        let coordinate_delta: [f64; 3] = std::array::from_fn(|axis| {
            self.center_offset[axis] + local[axis].clamp(0.0, 1.0) * self.local_factor
        });
        let parameter_delta = std::array::from_fn(|component| {
            self.extent
                * (0..3)
                    .map(|axis| coordinate_delta[axis] * self.axes[axis][component])
                    .sum::<f64>()
        });
        let delta_magnitude_squared = parameter_delta
            .iter()
            .map(|value| value * value)
            .sum::<f64>();
        if delta_magnitude_squared > 1.0e-16 {
            let parameter = std::array::from_fn(|axis| self.origin[axis] + parameter_delta[axis]);
            quaternion_escape_direct(parameter, &self.reference_orbit)
        } else {
            quaternion_escape_perturbed(parameter_delta, &self.reference_orbit)
        }
    }
}

fn quaternion_escape_direct(parameter: [f64; 4], reference: &[[f64; 4]]) -> FractalSample {
    let mut point = [0.0; 4];
    let mut orbit_trap = 1.0_f64;
    let mut escape = reference.len().saturating_sub(1) as f64;
    for (iteration, _) in reference.iter().skip(1).enumerate() {
        point = add(quaternion_square(point), parameter);
        let norm_squared = point.iter().map(|value| value * value).sum::<f64>();
        orbit_trap = orbit_trap.min((norm_squared - 1.0).abs());
        if norm_squared > 4.0 {
            escape = smooth_escape(iteration, norm_squared);
            break;
        }
    }
    color_sample(escape, orbit_trap, reference.len().saturating_sub(1))
}

fn quaternion_escape_perturbed(delta_parameter: [f64; 4], reference: &[[f64; 4]]) -> FractalSample {
    let mut delta = [0.0; 4];
    let mut orbit_trap = 1.0_f64;
    let mut escape = reference.len().saturating_sub(1) as f64;
    for iteration in 0..reference.len().saturating_sub(1) {
        let previous = reference[iteration];
        delta = add(
            add(
                add(
                    quaternion_product(previous, delta),
                    quaternion_product(delta, previous),
                ),
                quaternion_square(delta),
            ),
            delta_parameter,
        );
        let point = add(reference[iteration + 1], delta);
        let norm_squared = point.iter().map(|value| value * value).sum::<f64>();
        orbit_trap = orbit_trap.min((norm_squared - 1.0).abs());
        if norm_squared > 4.0 {
            escape = smooth_escape(iteration, norm_squared);
            break;
        }
    }
    color_sample(escape, orbit_trap, reference.len().saturating_sub(1))
}

fn smooth_escape(iteration: usize, norm_squared: f64) -> f64 {
    let log_magnitude = norm_squared.sqrt().ln();
    iteration as f64 + 1.0 - log_magnitude.ln() / std::f64::consts::LN_2
}

fn color_sample(escape: f64, orbit_trap: f64, color_iterations: usize) -> FractalSample {
    let trap = (orbit_trap * 255.0).round().clamp(0.0, 255.0) as u8;
    let hue = (escape * 23.0 + f64::from(trap) * 2.0).rem_euclid(360.0);
    let brightness = 0.58 + 0.38 * escape / color_iterations.max(1) as f64;
    let [red, green, blue] = hsv(hue as f64, 0.82, brightness);
    FractalSample {
        escape,
        color: [red, green, blue, 170],
    }
}

fn add(left: [f64; 4], right: [f64; 4]) -> [f64; 4] {
    std::array::from_fn(|axis| left[axis] + right[axis])
}

fn quaternion_square(value: [f64; 4]) -> [f64; 4] {
    [
        2.0 * value[0] * value[3],
        2.0 * value[1] * value[3],
        2.0 * value[2] * value[3],
        value[3] * value[3] - value[0] * value[0] - value[1] * value[1] - value[2] * value[2],
    ]
}

fn quaternion_product(left: [f64; 4], right: [f64; 4]) -> [f64; 4] {
    let [x, y, z, w] = left;
    let [a, b, c, d] = right;
    [
        w * a + x * d + y * c - z * b,
        w * b - x * c + y * d + z * a,
        w * c + x * b - y * a + z * d,
        w * d - x * a - y * b - z * c,
    ]
}

fn hsv(hue: f64, saturation: f64, value: f64) -> [u8; 3] {
    let chroma = value * saturation;
    let h = hue / 60.0;
    let x = chroma * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let [red, green, blue] = match h as u32 {
        0 => [chroma, x, 0.0],
        1 => [x, chroma, 0.0],
        2 => [0.0, chroma, x],
        3 => [0.0, x, chroma],
        4 => [x, 0.0, chroma],
        _ => [chroma, 0.0, x],
    };
    let offset = value - chroma;
    [red, green, blue].map(|channel| ((channel + offset) * 255.0).round() as u8)
}

fn decimal_unit() -> BigInt {
    BigInt::from(10u8).pow(FIXED_DECIMAL_PLACES)
}

fn index(cell: [usize; 3], resolution: usize) -> usize {
    (cell[0] * resolution + cell[1]) * resolution + cell[2]
}
