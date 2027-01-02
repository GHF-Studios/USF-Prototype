//! Address-aware shape descriptions and scale-local surface extraction.
use std::{collections::HashMap, fmt, sync::Arc};

use usf_core::runtime::SurfaceMeshMorphSnapshot;
use usf_core::{AddressedPosition, LocalPosition, Scale, ScalePathAddress};
use usf_ecs::Component;

mod surface_partition;

const VERTEX_KEY_SCALE: f64 = 1.0e12;
const DISTANCE_EPSILON: f64 = 1.0e-12;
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
    fn signed_distance(&self, at: &AddressedPosition) -> f64;

    /// Resolve address-dependent state once before sampling a local chart.
    /// Unknown shape implementations retain the fully addressed fallback.
    fn prepare_chart<'a>(&'a self, address: &ScalePathAddress) -> Box<dyn LocalImplicitShape + 'a> {
        Box::new(AddressedShapeEvaluator {
            shape: self,
            address: address.clone(),
        })
    }

    /// Conservative surface/region test. `false` guarantees that sampling the
    /// addressed cell cannot produce a boundary surface. Unknown shapes stay
    /// on the safe path and return `true`.
    fn may_intersect_surface(&self, _address: &ScalePathAddress) -> bool {
        true
    }
}

pub trait LocalImplicitShape: fmt::Debug + Send + Sync {
    fn signed_distance(&self, local: [f64; 3]) -> f64;

    /// Return the exact shape surface clipped to a scale-local region when
    /// the shape has an analytic representation. Implicit-only shapes keep
    /// using the sampled fallback below.
    fn exact_surface_region(&self, _min: [f64; 3], _max: [f64; 3]) -> Option<SurfaceMesh> {
        None
    }
}

#[derive(Debug)]
struct AddressedShapeEvaluator<'a, S: ImplicitShape + ?Sized> {
    shape: &'a S,
    address: ScalePathAddress,
}

impl<S: ImplicitShape + ?Sized> LocalImplicitShape for AddressedShapeEvaluator<'_, S> {
    fn signed_distance(&self, local: [f64; 3]) -> f64 {
        let mut addressed = AddressedPosition::new(self.address.clone(), LocalPosition::ORIGIN)
            .expect("origin is inside every local chart");
        addressed
            .translate(local)
            .expect("one sample remains representable in the address ladder");
        self.shape.signed_distance(&addressed)
    }
}

/// A box positioned in one addressed root cell, with its dimensions authored
/// in that cell's local units.
#[derive(Clone, Copy, Debug)]
pub struct RootCellBox {
    pub root_cell: [i64; 3],
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl ImplicitShape for RootCellBox {
    fn signed_distance(&self, at: &AddressedPosition) -> f64 {
        let [lower, upper] = self.bounds_in_address(at.address());

        let point = at.local().coordinates();
        let q = std::array::from_fn::<_, 3, _>(|axis| {
            (lower[axis] - point[axis]).max(point[axis] - upper[axis])
        });
        let outside = q
            .iter()
            .map(|value| value.max(0.0).powi(2))
            .sum::<f64>()
            .sqrt();
        outside + q.iter().copied().fold(f64::NEG_INFINITY, f64::max).min(0.0)
    }

    fn may_intersect_surface(&self, address: &ScalePathAddress) -> bool {
        let [lower, upper] = self.bounds_in_address(address);
        // The address path is evaluated through repeated radix transforms.
        // Keep a small local-chart guard band so roundoff at an exact cell
        // boundary can only retain extra work, never cull a real surface.
        const BOUNDARY_GUARD: f64 = 1.0e-12;
        let overlaps_cell = (0..3)
            .all(|axis| upper[axis] >= -BOUNDARY_GUARD && lower[axis] <= 1.0 + BOUNDARY_GUARD);
        if !overlaps_cell {
            return false;
        }
        let intersects = (0..3).any(|axis| {
            [lower[axis], upper[axis]].into_iter().any(|face| {
                (-BOUNDARY_GUARD..=1.0 + BOUNDARY_GUARD).contains(&face)
                    && (0..3).filter(|other| *other != axis).all(|other| {
                        upper[other] >= -BOUNDARY_GUARD && lower[other] <= 1.0 + BOUNDARY_GUARD
                    })
            })
        });
        intersects
    }

    fn prepare_chart<'a>(&'a self, address: &ScalePathAddress) -> Box<dyn LocalImplicitShape + 'a> {
        Box::new(RootCellBoxChart {
            bounds: self.bounds_in_address(address),
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct RootCellBoxChart {
    bounds: [[f64; 3]; 2],
}

impl LocalImplicitShape for RootCellBoxChart {
    fn signed_distance(&self, point: [f64; 3]) -> f64 {
        let [lower, upper] = self.bounds;
        let q = std::array::from_fn::<_, 3, _>(|axis| {
            (lower[axis] - point[axis]).max(point[axis] - upper[axis])
        });
        let outside = q
            .iter()
            .map(|value| value.max(0.0).powi(2))
            .sum::<f64>()
            .sqrt();
        outside + q.iter().copied().fold(f64::NEG_INFINITY, f64::max).min(0.0)
    }

    fn exact_surface_region(&self, min: [f64; 3], max: [f64; 3]) -> Option<SurfaceMesh> {
        let [box_min, box_max] = self.bounds;
        let mut builder = SurfaceMeshBuilder::default();
        for axis in 0..3 {
            let first = (axis + 1) % 3;
            let second = (axis + 2) % 3;
            for (plane, positive_normal) in [(box_min[axis], false), (box_max[axis], true)] {
                let on_owned_side = if positive_normal {
                    plane > min[axis] + DISTANCE_EPSILON
                        && plane <= max[axis] + DISTANCE_EPSILON
                } else {
                    plane >= min[axis] - DISTANCE_EPSILON
                        && plane < max[axis] - DISTANCE_EPSILON
                };
                if !on_owned_side {
                    continue;
                }
                let first_min = box_min[first].max(min[first]);
                let first_max = box_max[first].min(max[first]);
                let second_min = box_min[second].max(min[second]);
                let second_max = box_max[second].min(max[second]);
                if first_max - first_min <= DISTANCE_EPSILON
                    || second_max - second_min <= DISTANCE_EPSILON
                {
                    continue;
                }

                let mut corners = [[0.0; 3]; 4];
                corners[0][axis] = plane;
                corners[0][first] = first_min;
                corners[0][second] = second_min;
                corners[1] = corners[0];
                corners[1][first] = first_max;
                corners[2] = corners[1];
                corners[2][second] = second_max;
                corners[3] = corners[0];
                corners[3][second] = second_max;
                if !positive_normal {
                    corners.swap(1, 3);
                }
                builder.polygon(&corners, min, max);
            }
        }
        Some(builder.finish())
    }
}

impl RootCellBox {
    fn bounds_in_address(&self, address: &ScalePathAddress) -> [[f64; 3]; 2] {
        let root_offset = std::array::from_fn::<_, 3, _>(|axis| {
            (i128::from(self.root_cell[axis]) - i128::from(address.root_cell()[axis])) as f64
        });
        let mut bounds = [
            std::array::from_fn(|axis| root_offset[axis] + self.min[axis]),
            std::array::from_fn(|axis| root_offset[axis] + self.max[axis]),
        ];
        // Re-express the authored root-chart interval through each address
        // digit without flattening into one global coordinate.
        let radix = f64::from(Scale::RADIX);
        for cell in address.path() {
            let digits = cell.digits();
            for axis in 0..3 {
                // Match ChildCell::from_parent's subtraction-then-scale
                // order. `x * 10 - digit` is algebraically equivalent but
                // accumulates a different rounding error at deep paths.
                let lower = f64::from(digits[axis]) / radix;
                bounds[0][axis] = (bounds[0][axis] - lower) * radix;
                bounds[1][axis] = (bounds[1][axis] - lower) * radix;
            }
        }
        bounds
    }
}

/// Authored shape, root chart envelope, and within-chart extraction density.
#[derive(Clone, Debug)]
pub struct GeometryDefinition {
    pub scale: Scale,
    pub bounds: GeometryBounds,
    pub shape: Arc<dyn ImplicitShape>,
    /// Number of divisions per local chart axis. Independent of spatial scale.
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
        let profile_without_region_cull =
            std::env::var_os("USF_PROFILE_DISABLE_REGION_CULL").is_some();
        if address.root_scale() != self.scale
            || (!profile_without_region_cull && !self.shape.may_intersect_surface(address))
        {
            return SurfaceMesh::default();
        }
        let prepared = self.shape.prepare_chart(address);
        SurfaceMesh::sample_implicit(&*prepared, self.samples_per_axis)
    }

    /// Build a same-topology child morph and parent transition strip from this
    /// one authored shape. The strip spans one parent sampling cell around the
    /// child's addressed volume; its sample lattice aligns with the child's
    /// local lattice at the aperture boundary.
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
        let profile_without_region_cull =
            std::env::var_os("USF_PROFILE_DISABLE_REGION_CULL").is_some();
        if !profile_without_region_cull && !self.shape.may_intersect_surface(child_address) {
            return Some((
                SurfaceMeshMorphSnapshot {
                    parent_scale: parent_address.scale(),
                    source_vertices: Arc::from([]),
                    target_vertices: Arc::from([]),
                    triangles: Arc::from([]),
                    replacement_bounds: None,
                },
                SurfaceMeshMorphSnapshot {
                    parent_scale: parent_address.scale(),
                    source_vertices: Arc::from([]),
                    target_vertices: Arc::from([]),
                    triangles: Arc::from([]),
                    replacement_bounds: None,
                },
            ));
        }
        let cell = *child_address.path().last()?;
        surface_partition::build_transition(
            &*self.shape,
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
    fn sample_implicit(shape: &dyn LocalImplicitShape, divisions: usize) -> Self {
        Self::sample_implicit_region(shape, [0.0; 3], [1.0; 3], [divisions; 3])
    }

    fn sample_implicit_region(
        shape: &dyn LocalImplicitShape,
        min: [f64; 3],
        max: [f64; 3],
        divisions: [usize; 3],
    ) -> Self {
        if let Some(mesh) = shape.exact_surface_region(min, max) {
            return mesh;
        }
        let lattice_started = std::time::Instant::now();
        let stride = divisions.map(|count| count + 3);
        let mut values = vec![0.0; stride.iter().product()];
        let point = |indices: [usize; 3]| {
            std::array::from_fn(|axis| {
                let step = (max[axis] - min[axis]) / divisions[axis] as f64;
                min[axis] + (indices[axis] as f64 - 1.0) * step
            })
        };
        let index = |x: usize, y: usize, z: usize| (z * stride[1] + y) * stride[0] + x;

        for z in 0..stride[2] {
            for y in 0..stride[1] {
                for x in 0..stride[0] {
                    values[index(x, y, z)] = shape.signed_distance(point([x, y, z]));
                }
            }
        }
        let lattice_ms = lattice_started.elapsed().as_secs_f64() * 1_000.0;

        let polygonize_started = std::time::Instant::now();
        let mut builder = SurfaceMeshBuilder::default();
        let profile_without_cell_sign_cull =
            std::env::var_os("USF_PROFILE_DISABLE_CELL_SIGN_CULL").is_some();
        for z in 0..divisions[2] + 2 {
            for y in 0..divisions[1] + 2 {
                for x in 0..divisions[0] + 2 {
                    let cube = CUBE_CORNERS.map(|corner| {
                        let gx = x + corner[0];
                        let gy = y + corner[1];
                        let gz = z + corner[2];
                        (point([gx, gy, gz]), values[index(gx, gy, gz)])
                    });
                    // The tetrahedralizer cannot emit a triangle when all
                    // eight corner distances have the same strict sign. Skip
                    // those volume cells before visiting six tetrahedra.
                    // Keep zero-touching cells on the old path so exact
                    // addressed boundary behavior stays unchanged.
                    let minimum = cube
                        .iter()
                        .map(|(_, distance)| *distance)
                        .fold(f64::INFINITY, f64::min);
                    let maximum = cube
                        .iter()
                        .map(|(_, distance)| *distance)
                        .fold(f64::NEG_INFINITY, f64::max);
                    if !profile_without_cell_sign_cull && (minimum > 0.0 || maximum < 0.0) {
                        continue;
                    }
                    for tetrahedron in TETRAHEDRA {
                        let tetra = tetrahedron.map(|corner| cube[corner]);
                        polygonize_tetrahedron(tetra, &mut builder, min, max);
                    }
                }
            }
        }
        if std::env::var_os("USF_PROFILE_DETAIL").is_some() {
            eprintln!(
                "PROFILE surface sample divisions {divisions:?}: local SDF {:.3}ms, polygonize/dedup {:.3}ms",
                lattice_ms,
                polygonize_started.elapsed().as_secs_f64() * 1_000.0,
            );
        }
        builder.finish()
    }
}

#[derive(Default)]
struct SurfaceMeshBuilder {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    indices: HashMap<[i64; 3], u32>,
}

impl SurfaceMeshBuilder {
    fn vertex(&mut self, point: [f64; 3]) -> u32 {
        let key = point.map(|coordinate| (coordinate * VERTEX_KEY_SCALE).round() as i64);
        *self.indices.entry(key).or_insert_with(|| {
            let index = u32::try_from(self.vertices.len()).expect("mesh vertex count fits u32");
            self.vertices.push(point);
            index
        })
    }

    fn polygon(&mut self, points: &[[f64; 3]], min: [f64; 3], max: [f64; 3]) {
        // Most isosurface polygons are already inside the sampled region. In
        // that case each Sutherland-Hodgman pass is an identity operation, so
        // avoid six full polygon walks and two scratch-buffer copies.
        let already_inside = points.iter().all(|point| {
            (0..3).all(|axis| {
                point[axis] >= min[axis] - DISTANCE_EPSILON
                    && point[axis] <= max[axis] + DISTANCE_EPSILON
            })
        });
        if already_inside {
            self.triangulate(points);
            return;
        }

        const CLIP_CAPACITY: usize = 16;
        let mut current = [[0.0; 3]; CLIP_CAPACITY];
        let mut next = [[0.0; 3]; CLIP_CAPACITY];
        current[..points.len()].copy_from_slice(points);
        let mut length = points.len();
        for axis in 0..3 {
            length = clip_polygon_into(&current[..length], axis, min[axis], true, &mut next);
            std::mem::swap(&mut current, &mut next);
            length = clip_polygon_into(&current[..length], axis, max[axis], false, &mut next);
            std::mem::swap(&mut current, &mut next);
        }
        if length < 3 {
            return;
        }
        self.triangulate(&current[..length]);
    }

    fn triangulate(&mut self, polygon: &[[f64; 3]]) {
        for index in 1..polygon.len() - 1 {
            let triangle = [polygon[0], polygon[index], polygon[index + 1]];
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
            crossings[crossing_count] =
                std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * fraction);
            crossing_count += 1;
        }
    }
    let mut unique_count = 0;
    for index in 0..crossing_count {
        let duplicate = unique_count > 0
            && (0..3).all(|axis| {
                (crossings[index][axis] - crossings[unique_count - 1][axis]).abs()
                    <= DISTANCE_EPSILON
            });
        if !duplicate {
            crossings[unique_count] = crossings[index];
            unique_count += 1;
        }
    }
    if unique_count < 3 {
        return;
    }
    let crossings = &mut crossings[..unique_count];
    order_polygon(crossings);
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

fn clip_polygon_into(
    polygon: &[[f64; 3]],
    axis: usize,
    boundary: f64,
    keep_greater: bool,
    output: &mut [[f64; 3]],
) -> usize {
    if polygon.is_empty() {
        return 0;
    }
    let inside = |point: [f64; 3]| {
        if keep_greater {
            point[axis] >= boundary - DISTANCE_EPSILON
        } else {
            point[axis] <= boundary + DISTANCE_EPSILON
        }
    };
    let mut output_len = 0;
    let mut previous = *polygon.last().expect("non-empty polygon checked above");
    let mut previous_inside = inside(previous);
    for current in polygon.iter().copied() {
        let current_inside = inside(current);
        if current_inside != previous_inside {
            let fraction =
                ((boundary - previous[axis]) / (current[axis] - previous[axis])).clamp(0.0, 1.0);
            output[output_len] = std::array::from_fn(|component| {
                previous[component] + (current[component] - previous[component]) * fraction
            });
            output_len += 1;
        }
        if current_inside {
            output[output_len] = current;
            output_len += 1;
        }
        previous = current;
        previous_inside = current_inside;
    }
    output_len
}

#[cfg(test)]
mod tests {
    use super::{LocalImplicitShape, RootCellBoxChart, SurfaceMesh};

    #[test]
    fn analytic_box_surface_is_exact_and_outward_wound() {
        let shape = RootCellBoxChart {
            bounds: [[0.25; 3], [0.75; 3]],
        };
        let mesh = SurfaceMesh::sample_implicit_region(&shape, [0.0; 3], [1.0; 3], [10; 3]);

        assert_eq!(mesh.vertices.len(), 8);
        assert_eq!(mesh.triangles.len(), 12);
        for triangle in mesh.triangles.iter() {
            let [a, b, c] = triangle.map(|index| mesh.vertices[index as usize]);
            let ab = std::array::from_fn::<_, 3, _>(|axis| b[axis] - a[axis]);
            let ac = std::array::from_fn::<_, 3, _>(|axis| c[axis] - a[axis]);
            let normal = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];
            let center = std::array::from_fn::<_, 3, _>(|axis| (a[axis] + b[axis] + c[axis]) / 3.0);
            let outward = std::array::from_fn::<_, 3, _>(|axis| center[axis] - 0.5);
            assert!(normal.iter().zip(outward).map(|(a, b)| a * b).sum::<f64>() > 0.0);
        }
    }

    #[test]
    fn analytic_box_face_on_chart_boundary_has_one_owner() {
        let shape = RootCellBoxChart {
            bounds: [[0.5, 0.25, 0.25], [0.75; 3]],
        };
        let lower_chart = shape
            .exact_surface_region([0.0, 0.0, 0.0], [0.5, 1.0, 1.0])
            .expect("box provides an exact surface");
        let upper_chart = shape
            .exact_surface_region([0.5, 0.0, 0.0], [1.0, 1.0, 1.0])
            .expect("box provides an exact surface");

        assert!(lower_chart.triangles.is_empty());
        assert_eq!(upper_chart.triangles.len(), 12);
        assert!(upper_chart.vertices.iter().any(|point| point[0] == 0.5));
    }
}
