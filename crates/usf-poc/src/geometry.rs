//! Address-aware shape descriptions and scale-local surface extraction.
use std::{collections::HashMap, fmt, sync::Arc};

use usf_core::runtime::SurfaceMeshMorphSnapshot;
use usf_core::{LocalPosition, Scale, ScalePathAddress};
use usf_ecs::Component;

mod surface_partition;

const VERTEX_KEY_SCALE: f64 = 1.0e12;
const DISTANCE_EPSILON: f64 = 1.0e-12;
const MAX_CLIPPED_POLYGON_POINTS: usize = 12;
const TETRAHEDRA: [[usize; 4]; 6] = [
    [0, 5, 1, 6],
    [0, 1, 2, 6],
    [0, 2, 3, 6],
    [0, 3, 7, 6],
    [0, 7, 4, 6],
    [0, 4, 5, 6],
];
const CUBE_CORNERS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [1, 1, 1],
    [0, 1, 1],
];

/// Authored shape behavior. Distances are local to `at`'s chart; negative is
/// inside, positive is outside. Implementations must not flatten the address
/// path into one canonical-coordinate float.
pub trait ImplicitShape: fmt::Debug + Send + Sync {
    /// Evaluate a point in one scale-local chart. `local` may extend slightly
    /// beyond `[0, 1]` for the mesher's neighbor stencil; it is the continuous
    /// extension of this chart, not a flattened global position.
    fn signed_distance(&self, address: &ScalePathAddress, local: [f64; 3]) -> f64;

    /// Provide an exact surface patch for one bounded local chart region when
    /// the authored shape has a representation that can do so. `None` leaves
    /// the region to the implicit sampler. Returned vertices are scale-local;
    /// the chart region bounds ownership, but do not quantize vertex positions.
    fn exact_surface_in_region(
        &self,
        _address: &ScalePathAddress,
        _region: [[f64; 3]; 2],
    ) -> Option<SurfaceMesh> {
        None
    }

    /// Return `false` only when authored shape knowledge proves there is no
    /// zero surface inside these scale-local bounds. The conservative default
    /// keeps transition refinement available for shapes whose fine detail may
    /// be absent from their current coarse mesh.
    fn surface_may_intersect_chart_bounds(
        &self,
        _address: &ScalePathAddress,
        _bounds: [[f64; 3]; 2],
    ) -> bool {
        true
    }

    /// Prepare address-dependent data once per chart instead of rebuilding it
    /// for every lattice sample. Simple shapes inherit the borrowing adapter;
    /// expensive shapes can cache their scale-window transforms here.
    fn prepare_chart<'a>(
        &'a self,
        address: &'a ScalePathAddress,
    ) -> Box<dyn PreparedImplicitShape + 'a> {
        Box::new(BorrowedChart {
            shape: self,
            address,
        })
    }
}

pub trait PreparedImplicitShape {
    fn signed_distance(&self, local: [f64; 3]) -> f64;

    /// Optionally prove whether a scale-local box intersects the zero surface.
    /// `None` means the shape has no such acceleration; `Some(false)` must be
    /// a conservative proof so the sampler can skip the whole box safely.
    fn surface_may_intersect_bounds(&self, _bounds: [[f64; 3]; 2]) -> Option<bool> {
        None
    }

    /// A conservative spatial Lipschitz bound enables empty-region pruning.
    /// Return `None` when the authored field cannot provide that guarantee.
    fn lipschitz_bound(&self) -> Option<f64> {
        None
    }
}

struct BorrowedChart<'a, Shape: ImplicitShape + ?Sized> {
    shape: &'a Shape,
    address: &'a ScalePathAddress,
}

impl<Shape: ImplicitShape + ?Sized> PreparedImplicitShape for BorrowedChart<'_, Shape> {
    fn signed_distance(&self, local: [f64; 3]) -> f64 {
        self.shape.signed_distance(self.address, local)
    }
}

/// A box positioned in one addressed root cell, with its dimensions authored
/// in that cell's local units.
#[derive(Clone, Copy, Debug)]
pub struct RootCellBox {
    pub root_cell: [i64; 3],
    pub center: [f64; 3],
    pub half_extent: [f64; 3],
}

impl ImplicitShape for RootCellBox {
    fn signed_distance(&self, address: &ScalePathAddress, local: [f64; 3]) -> f64 {
        RootCellBoxChart::new(self, address).signed_distance(local)
    }

    fn prepare_chart<'a>(
        &'a self,
        address: &'a ScalePathAddress,
    ) -> Box<dyn PreparedImplicitShape + 'a> {
        Box::new(RootCellBoxChart::new(self, address))
    }

    fn exact_surface_in_region(
        &self,
        address: &ScalePathAddress,
        region: [[f64; 3]; 2],
    ) -> Option<SurfaceMesh> {
        Some(RootCellBoxChart::new(self, address).surface_in_region(region))
    }

    fn surface_may_intersect_chart_bounds(
        &self,
        address: &ScalePathAddress,
        bounds: [[f64; 3]; 2],
    ) -> bool {
        let chart = RootCellBoxChart::new(self, address);
        (0..3).all(|axis| {
            chart.upper[axis] >= bounds[0][axis] && chart.lower[axis] <= bounds[1][axis]
        })
    }
}

struct RootCellBoxChart {
    lower: [f64; 3],
    upper: [f64; 3],
}

impl RootCellBoxChart {
    fn new(shape: &RootCellBox, address: &ScalePathAddress) -> Self {
        let root_offset = std::array::from_fn::<_, 3, _>(|axis| {
            (i128::from(shape.root_cell[axis]) - i128::from(address.root_cell()[axis])) as f64
        });
        let mut lower = std::array::from_fn::<_, 3, _>(|axis| {
            root_offset[axis] + shape.center[axis] - shape.half_extent[axis]
        });
        let mut upper = std::array::from_fn::<_, 3, _>(|axis| {
            root_offset[axis] + shape.center[axis] + shape.half_extent[axis]
        });

        // Re-express the authored root-chart interval through each address
        // digit. Never collapse a fine sample back into one root-scale float:
        // after enough scales, that would erase distinct local samples near a
        // surface and make the extracted mesh depend on f64's global precision.
        let radix = f64::from(Scale::RADIX);
        for cell in address.path() {
            let digits = cell.digits();
            for axis in 0..3 {
                let offset = f64::from(digits[axis]);
                lower[axis] = lower[axis] * radix - offset;
                upper[axis] = upper[axis] * radix - offset;
            }
        }

        Self { lower, upper }
    }

    fn surface_in_region(&self, region: [[f64; 3]; 2]) -> SurfaceMesh {
        let mut builder = SurfaceMeshBuilder::with_capacity(24);
        let other_axes = [[1, 2], [2, 0], [0, 1]];
        for axis in 0..3 {
            let [u, v] = other_axes[axis];
            for positive_side in [false, true] {
                let plane = if positive_side {
                    self.upper[axis]
                } else {
                    self.lower[axis]
                };
                if plane < region[0][axis] || plane > region[1][axis] {
                    continue;
                }
                let u_min = self.lower[u].max(region[0][u]);
                let u_max = self.upper[u].min(region[1][u]);
                let v_min = self.lower[v].max(region[0][v]);
                let v_max = self.upper[v].min(region[1][v]);
                if u_min >= u_max || v_min >= v_max {
                    continue;
                }
                let mut corners = [
                    [u_min, v_min],
                    [u_max, v_min],
                    [u_max, v_max],
                    [u_min, v_max],
                ]
                .map(|[u_value, v_value]| {
                    std::array::from_fn(|coordinate| match coordinate {
                        value if value == axis => plane,
                        value if value == u => u_value,
                        _ => v_value,
                    })
                });
                if !positive_side {
                    corners.reverse();
                }
                builder.polygon(&corners, region[0], region[1]);
            }
        }
        builder.finish()
    }
}

impl PreparedImplicitShape for RootCellBoxChart {
    fn signed_distance(&self, local: [f64; 3]) -> f64 {
        let q = std::array::from_fn::<_, 3, _>(|axis| {
            (self.lower[axis] - local[axis]).max(local[axis] - self.upper[axis])
        });
        let outside = q
            .iter()
            .map(|value| value.max(0.0).powi(2))
            .sum::<f64>()
            .sqrt();
        outside + q.iter().copied().fold(f64::NEG_INFINITY, f64::max).min(0.0)
    }

    fn lipschitz_bound(&self) -> Option<f64> {
        Some(1.0)
    }
}

/// Authored shape, root chart envelope, and implicit-fallback sampling density.
#[derive(Clone, Debug)]
pub struct GeometryDefinition {
    pub scale: Scale,
    pub bounds: GeometryBounds,
    pub shape: Arc<dyn ImplicitShape>,
    /// Number of divisions per local chart axis when the shape has no exact
    /// region surface. This controls approximation, not chunk addressing.
    pub samples_per_axis: usize,
}

impl GeometryDefinition {
    pub fn implicit(
        scale: Scale,
        bounds: GeometryBounds,
        shape: Arc<dyn ImplicitShape>,
        samples_per_axis: usize,
    ) -> Self {
        Self {
            scale,
            bounds,
            shape,
            samples_per_axis: samples_per_axis.max(2),
        }
    }

    pub(crate) fn valid(&self) -> bool {
        self.samples_per_axis >= 2
            && (0..3).all(|axis| {
                self.bounds.min[axis].is_finite()
                    && self.bounds.max[axis].is_finite()
                    && self.bounds.min[axis] < self.bounds.max[axis]
                    && self.bounds.min[axis] >= 0.0
                    && self.bounds.max[axis] <= 1.0
            })
    }

    pub(crate) fn bounds(&self) -> Option<GeometryBounds> {
        self.valid().then_some(self.bounds)
    }

    pub(crate) fn mesh(&self, address: &ScalePathAddress) -> SurfaceMesh {
        if address.root_scale() != self.scale {
            return SurfaceMesh::default();
        }
        surface_in_region(
            &self.shape,
            address,
            [[0.0; 3], [1.0; 3]],
            [self.samples_per_axis; 3],
        )
    }

    /// Build a child morph and parent transition strip from this one authored
    /// shape. Both use the same exact-surface provider or implicit fallback as
    /// ordinary chart meshes; the strip region surrounds the child volume.
    pub(crate) fn transition_meshes(
        &self,
        parent_address: &ScalePathAddress,
        child_address: &ScalePathAddress,
        parent_mesh: &SurfaceMesh,
        child_mesh: &SurfaceMesh,
    ) -> Option<(SurfaceMeshMorphSnapshot, SurfaceMeshMorphSnapshot)> {
        if child_address.path().len() != parent_address.path().len() + 1
            || child_address.parent()? != *parent_address
            || parent_address.root_scale() != self.scale
        {
            return None;
        }
        let cell = *child_address.path().last()?;
        surface_partition::build_transition(
            &self.shape,
            self.samples_per_axis,
            parent_address,
            cell,
            child_address.scale(),
            parent_mesh,
            child_mesh,
        )
    }
}

/// Axis-aligned local bounding envelope for a scale-local model.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct GeometryBounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl GeometryBounds {
    pub fn contains(self, position: LocalPosition) -> bool {
        let point = position.coordinates();
        (0..3).all(|axis| self.min[axis] <= point[axis] && point[axis] < self.max[axis])
    }

    pub fn center(self) -> [f64; 3] {
        std::array::from_fn(|axis| (self.min[axis] + self.max[axis]) * 0.5)
    }

    pub fn half_extent(self) -> [f64; 3] {
        std::array::from_fn(|axis| (self.max[axis] - self.min[axis]) * 0.5)
    }
}

/// Indexed local isosurface. Empty colors select the renderer default.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct SurfaceMesh {
    pub vertices: Arc<[[f64; 3]]>,
    pub triangles: Arc<[[u32; 3]]>,
    pub vertex_colors: Arc<[[u8; 4]]>,
}

impl SurfaceMesh {
    fn sample_implicit_region(
        shape: &Arc<dyn ImplicitShape>,
        address: &ScalePathAddress,
        min: [f64; 3],
        max: [f64; 3],
        divisions: [usize; 3],
    ) -> Self {
        let shape = shape.prepare_chart(address);
        let stride = divisions.map(|count| count + 3);
        let mut values = vec![f64::NAN; stride.iter().product()];
        let point = |indices: [f64; 3]| {
            std::array::from_fn(|axis| {
                let step = (max[axis] - min[axis]) / divisions[axis] as f64;
                min[axis] + (indices[axis] - 1.0) * step
            })
        };
        let index = |x: usize, y: usize, z: usize| (z * stride[1] + y) * stride[0] + x;

        let cell_counts = divisions.map(|count| count + 2);
        const BLOCK_CELLS: usize = 4;
        // Avoid spending interval-bound work on the small per-scale meshes.
        const MIN_CELLS_FOR_BOUNDS_CULLING: usize = 10_000;
        let cell_index =
            |x: usize, y: usize, z: usize| (z * cell_counts[1] + y) * cell_counts[0] + x;
        let active_cells = shape
            .lipschitz_bound()
            .and_then(|bound| {
                (bound.is_finite() && bound >= 0.0).then(|| {
                    let mut active = vec![false; cell_counts.iter().product()];
                    let steps = std::array::from_fn::<_, 3, _>(|axis| {
                        (max[axis] - min[axis]) / divisions[axis] as f64
                    });
                    for z in (0..cell_counts[2]).step_by(BLOCK_CELLS) {
                        let z_end = (z + BLOCK_CELLS).min(cell_counts[2]);
                        for y in (0..cell_counts[1]).step_by(BLOCK_CELLS) {
                            let y_end = (y + BLOCK_CELLS).min(cell_counts[1]);
                            for x in (0..cell_counts[0]).step_by(BLOCK_CELLS) {
                                let x_end = (x + BLOCK_CELLS).min(cell_counts[0]);
                                let widths = [x_end - x, y_end - y, z_end - z];
                                let center = [
                                    (x + x_end) as f64 * 0.5,
                                    (y + y_end) as f64 * 0.5,
                                    (z + z_end) as f64 * 0.5,
                                ];
                                let radius = (0..3)
                                    .map(|axis| (steps[axis] * widths[axis] as f64 * 0.5).powi(2))
                                    .sum::<f64>()
                                    .sqrt();
                                let distance = shape.signed_distance(point(center));
                                if !distance.is_finite() || distance.abs() <= bound * radius {
                                    for cell_z in z..z_end {
                                        for cell_y in y..y_end {
                                            for cell_x in x..x_end {
                                                active[cell_index(cell_x, cell_y, cell_z)] = true;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    active
                })
            })
            .or_else(|| {
                if cell_counts.iter().product::<usize>() <= MIN_CELLS_FOR_BOUNDS_CULLING {
                    return None;
                }
                let mut active = vec![false; cell_counts.iter().product()];
                for z in (0..cell_counts[2]).step_by(BLOCK_CELLS) {
                    let z_end = (z + BLOCK_CELLS).min(cell_counts[2]);
                    for y in (0..cell_counts[1]).step_by(BLOCK_CELLS) {
                        let y_end = (y + BLOCK_CELLS).min(cell_counts[1]);
                        for x in (0..cell_counts[0]).step_by(BLOCK_CELLS) {
                            let x_end = (x + BLOCK_CELLS).min(cell_counts[0]);
                            let bounds = [
                                point([x as f64, y as f64, z as f64]),
                                point([x_end as f64, y_end as f64, z_end as f64]),
                            ];
                            let Some(surface_may_intersect) =
                                shape.surface_may_intersect_bounds(bounds)
                            else {
                                return None;
                            };
                            if surface_may_intersect {
                                for cell_z in z..z_end {
                                    for cell_y in y..y_end {
                                        for cell_x in x..x_end {
                                            active[cell_index(cell_x, cell_y, cell_z)] = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Some(active)
            });

        // Most isosurface complexity grows with sampled area, not sampled
        // volume. Reserving against the three chart faces avoids repeated
        // growth while keeping the allocation far below a dense-volume mesh.
        let surface_cells =
            divisions[0] * divisions[1] + divisions[1] * divisions[2] + divisions[2] * divisions[0];
        let estimated_vertices = surface_cells.saturating_mul(2);
        let mut builder = SurfaceMeshBuilder::with_capacity(estimated_vertices);
        for z in 0..divisions[2] + 2 {
            for y in 0..divisions[1] + 2 {
                for x in 0..divisions[0] + 2 {
                    if active_cells
                        .as_ref()
                        .is_some_and(|active| !active[cell_index(x, y, z)])
                    {
                        continue;
                    }
                    let cube = CUBE_CORNERS.map(|corner| {
                        let gx = x + corner[0];
                        let gy = y + corner[1];
                        let gz = z + corner[2];
                        let value_index = index(gx, gy, gz);
                        if values[value_index].is_nan() {
                            values[value_index] =
                                shape.signed_distance(point([gx as f64, gy as f64, gz as f64]));
                        }
                        (
                            point([gx as f64, gy as f64, gz as f64]),
                            values[value_index],
                        )
                    });
                    if cube.iter().any(|(_, distance)| !distance.is_finite()) {
                        continue;
                    }
                    let has_inside = cube.iter().any(|(_, distance)| *distance < 0.0);
                    let has_outside = cube.iter().any(|(_, distance)| *distance >= 0.0);
                    if !has_inside || !has_outside {
                        continue;
                    }
                    for tetrahedron in TETRAHEDRA {
                        let tetra = tetrahedron.map(|corner| cube[corner]);
                        polygonize_tetrahedron(tetra, &mut builder, min, max);
                    }
                }
            }
        }
        let mesh = builder.finish();
        mesh
    }
}

/// Realize a shape within one local chart region. Exact surface providers get
/// first choice; implicit sampling is the bounded approximation fallback.
pub(super) fn surface_in_region(
    shape: &Arc<dyn ImplicitShape>,
    address: &ScalePathAddress,
    region: [[f64; 3]; 2],
    divisions: [usize; 3],
) -> SurfaceMesh {
    shape
        .exact_surface_in_region(address, region)
        .unwrap_or_else(|| {
            SurfaceMesh::sample_implicit_region(shape, address, region[0], region[1], divisions)
        })
}

struct SurfaceMeshBuilder {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    indices: HashMap<[i64; 3], u32>,
}

impl SurfaceMeshBuilder {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(capacity),
            triangles: Vec::with_capacity(capacity.saturating_mul(2)),
            indices: HashMap::with_capacity(capacity),
        }
    }

    fn vertex(&mut self, point: [f64; 3]) -> u32 {
        let key = point.map(|coordinate| (coordinate * VERTEX_KEY_SCALE).round() as i64);
        *self.indices.entry(key).or_insert_with(|| {
            let index = u32::try_from(self.vertices.len()).expect("mesh vertex count fits u32");
            self.vertices.push(point);
            index
        })
    }

    fn polygon(&mut self, points: &[[f64; 3]], min: [f64; 3], max: [f64; 3]) {
        let mut clipped = [[0.0; 3]; MAX_CLIPPED_POLYGON_POINTS];
        clipped[..points.len()].copy_from_slice(points);
        let mut clipped_count = points.len();
        for axis in 0..3 {
            let (next, next_count) = clip_polygon(&clipped[..clipped_count], axis, min[axis], true);
            clipped = next;
            clipped_count = next_count;
            let (next, next_count) =
                clip_polygon(&clipped[..clipped_count], axis, max[axis], false);
            clipped = next;
            clipped_count = next_count;
        }
        if clipped_count < 3 {
            return;
        }
        for index in 1..clipped_count - 1 {
            let triangle = [clipped[0], clipped[index], clipped[index + 1]];
            let ab = std::array::from_fn::<_, 3, _>(|axis| triangle[1][axis] - triangle[0][axis]);
            let ac = std::array::from_fn::<_, 3, _>(|axis| triangle[2][axis] - triangle[0][axis]);
            let cross = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];
            if cross.iter().map(|value| value * value).sum::<f64>() <= 1.0e-28 {
                continue;
            }
            let indexed = triangle.map(|point| self.vertex(point));
            if indexed[0] != indexed[1] && indexed[1] != indexed[2] && indexed[2] != indexed[0] {
                self.triangles.push(indexed);
            }
        }
    }

    fn finish(self) -> SurfaceMesh {
        SurfaceMesh {
            vertices: Arc::from(self.vertices),
            triangles: Arc::from(self.triangles),
            vertex_colors: Arc::from([]),
        }
    }
}

fn polygonize_tetrahedron(
    tetra: [([f64; 3], f64); 4],
    builder: &mut SurfaceMeshBuilder,
    min: [f64; 3],
    max: [f64; 3],
) {
    let mut crossings = [[0.0; 3]; 4];
    let mut crossing_count = 0;
    for first in 0..4 {
        for second in first + 1..4 {
            let (a, da) = tetra[first];
            let (b, db) = tetra[second];
            if (da < 0.0) == (db < 0.0) || (da == 0.0 && db == 0.0) {
                continue;
            }
            let denominator = da - db;
            if denominator.abs() <= f64::EPSILON {
                continue;
            }
            let fraction = (da / denominator).clamp(0.0, 1.0);
            let point = std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * fraction);
            if crossings[..crossing_count].iter().any(|existing| {
                (0..3).all(|axis| (existing[axis] - point[axis]).abs() <= DISTANCE_EPSILON)
            }) {
                continue;
            }
            crossings[crossing_count] = point;
            crossing_count += 1;
        }
    }
    if crossing_count < 3 {
        return;
    }
    let crossings = &mut crossings[..crossing_count];
    if crossing_count == 4 {
        order_polygon(crossings);
    }
    orient_polygon_outward(crossings, &tetra);
    builder.polygon(crossings, min, max);
}

/// Order an implicit-surface polygon so its normal points from the negative
/// (solid) side toward the positive (empty) side. Surface rendering relies on
/// this winding to cull the hidden inside faces of opaque geometry.
fn orient_polygon_outward(points: &mut [[f64; 3]], tetra: &[([f64; 3], f64); 4]) {
    let mut inside = [0.0; 3];
    let mut inside_count = 0;
    let mut outside = [0.0; 3];
    let mut outside_count = 0;
    for (point, distance) in tetra {
        if *distance < 0.0 {
            for axis in 0..3 {
                inside[axis] += point[axis];
            }
            inside_count += 1;
        } else {
            for axis in 0..3 {
                outside[axis] += point[axis];
            }
            outside_count += 1;
        }
    }
    if inside_count == 0 || outside_count == 0 || points.len() < 3 {
        return;
    }
    for axis in 0..3 {
        inside[axis] /= inside_count as f64;
        outside[axis] /= outside_count as f64;
    }
    let edge_a = std::array::from_fn::<_, 3, _>(|axis| points[1][axis] - points[0][axis]);
    let edge_b = std::array::from_fn::<_, 3, _>(|axis| points[2][axis] - points[0][axis]);
    let normal = [
        edge_a[1] * edge_b[2] - edge_a[2] * edge_b[1],
        edge_a[2] * edge_b[0] - edge_a[0] * edge_b[2],
        edge_a[0] * edge_b[1] - edge_a[1] * edge_b[0],
    ];
    let outward = std::array::from_fn::<_, 3, _>(|axis| outside[axis] - inside[axis]);
    let alignment = (0..3).map(|axis| normal[axis] * outward[axis]).sum::<f64>();
    if alignment < 0.0 {
        points.reverse();
    }
}

fn order_polygon(points: &mut [[f64; 3]]) {
    let center = std::array::from_fn::<_, 3, _>(|axis| {
        points.iter().map(|point| point[axis]).sum::<f64>() / points.len() as f64
    });
    let mut normal = [0.0; 3];
    'find_normal: for first in 1..points.len() {
        for second in first + 1..points.len() {
            let a = std::array::from_fn::<_, 3, _>(|axis| points[first][axis] - points[0][axis]);
            let b = std::array::from_fn::<_, 3, _>(|axis| points[second][axis] - points[0][axis]);
            normal = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            if normal.iter().any(|value| value.abs() > DISTANCE_EPSILON) {
                break 'find_normal;
            }
        }
    }
    let normal_length = normal.iter().map(|value| value * value).sum::<f64>().sqrt();
    if normal_length <= f64::EPSILON {
        return;
    }
    normal = normal.map(|value| value / normal_length);
    let u = std::array::from_fn::<_, 3, _>(|axis| points[0][axis] - center[axis]);
    let u_length = u.iter().map(|value| value * value).sum::<f64>().sqrt();
    if u_length <= f64::EPSILON {
        return;
    }
    let u = u.map(|value| value / u_length);
    let v = [
        normal[1] * u[2] - normal[2] * u[1],
        normal[2] * u[0] - normal[0] * u[2],
        normal[0] * u[1] - normal[1] * u[0],
    ];
    points.sort_by(|left, right| {
        let angle = |point: &[f64; 3]| {
            let offset = std::array::from_fn::<_, 3, _>(|axis| point[axis] - center[axis]);
            let du = (0..3).map(|axis| offset[axis] * u[axis]).sum::<f64>();
            let dv = (0..3).map(|axis| offset[axis] * v[axis]).sum::<f64>();
            dv.atan2(du)
        };
        angle(left).total_cmp(&angle(right))
    });
}

fn clip_polygon(
    polygon: &[[f64; 3]],
    axis: usize,
    boundary: f64,
    keep_greater: bool,
) -> ([[f64; 3]; MAX_CLIPPED_POLYGON_POINTS], usize) {
    let mut output = [[0.0; 3]; MAX_CLIPPED_POLYGON_POINTS];
    if polygon.is_empty() {
        return (output, 0);
    }
    let inside = |point: [f64; 3]| {
        if keep_greater {
            point[axis] >= boundary - DISTANCE_EPSILON
        } else {
            point[axis] <= boundary + DISTANCE_EPSILON
        }
    };
    let mut output_count = 0;
    let mut previous = polygon[polygon.len() - 1];
    let mut previous_inside = inside(previous);
    for &current in polygon {
        let current_inside = inside(current);
        if current_inside != previous_inside {
            let fraction =
                ((boundary - previous[axis]) / (current[axis] - previous[axis])).clamp(0.0, 1.0);
            output[output_count] = std::array::from_fn(|component| {
                previous[component] + (current[component] - previous[component]) * fraction
            });
            output_count += 1;
        }
        if current_inside {
            output[output_count] = current;
            output_count += 1;
        }
        previous = current;
        previous_inside = current_inside;
    }
    debug_assert!(output_count <= MAX_CLIPPED_POLYGON_POINTS);
    (output, output_count)
}
