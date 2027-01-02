//! Address-aware shape descriptions and scale-local surface extraction.
use std::{collections::HashMap, fmt, sync::Arc};

use usf_core::{AddressedPosition, LocalPosition, Scale, ScalePathAddress};
use usf_core::runtime::SurfaceMeshMorphSnapshot;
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
    fn signed_distance(&self, at: &AddressedPosition) -> f64 {
        let address = at.address();
        let root_offset = std::array::from_fn::<_, 3, _>(|axis| {
            (i128::from(self.root_cell[axis]) - i128::from(address.root_cell()[axis])) as f64
        });
        let mut lower = std::array::from_fn::<_, 3, _>(|axis| {
            root_offset[axis] + self.center[axis] - self.half_extent[axis]
        });
        let mut upper = std::array::from_fn::<_, 3, _>(|axis| {
            root_offset[axis] + self.center[axis] + self.half_extent[axis]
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

        let point = at.local().coordinates();
        let q = std::array::from_fn::<_, 3, _>(|axis| {
            (lower[axis] - point[axis]).max(point[axis] - upper[axis])
        });
        let outside = q.iter().map(|value| value.max(0.0).powi(2)).sum::<f64>().sqrt();
        outside + q.iter().copied().fold(f64::NEG_INFINITY, f64::max).min(0.0)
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
        if address.root_scale() != self.scale {
            return SurfaceMesh::default();
        }
        SurfaceMesh::sample_implicit(&*self.shape, address, self.samples_per_axis)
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
    fn sample_implicit(shape: &dyn ImplicitShape, address: &ScalePathAddress, divisions: usize) -> Self {
        Self::sample_implicit_region(
            shape,
            address,
            [0.0; 3],
            [1.0; 3],
            [divisions; 3],
        )
    }

    fn sample_implicit_region(
        shape: &dyn ImplicitShape,
        address: &ScalePathAddress,
        min: [f64; 3],
        max: [f64; 3],
        divisions: [usize; 3],
    ) -> Self {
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
                    let mut addressed = AddressedPosition::new(
                        address.clone(),
                        LocalPosition::ORIGIN,
                    )
                    .expect("origin is inside every local chart");
                    addressed
                        .translate(point([x, y, z]))
                        .expect("one sample remains representable in the address ladder");
                    values[index(x, y, z)] = shape.signed_distance(&addressed);
                }
            }
        }

        let mut builder = SurfaceMeshBuilder::default();
        for z in 0..divisions[2] + 2 {
            for y in 0..divisions[1] + 2 {
                for x in 0..divisions[0] + 2 {
                    let cube = CUBE_CORNERS.map(|corner| {
                        let gx = x + corner[0];
                        let gy = y + corner[1];
                        let gz = z + corner[2];
                        (point([gx, gy, gz]), values[index(gx, gy, gz)])
                    });
                    for tetrahedron in TETRAHEDRA {
                        let tetra = tetrahedron.map(|corner| cube[corner]);
                        polygonize_tetrahedron(tetra, &mut builder, min, max);
                    }
                }
            }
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

    fn polygon(&mut self, mut points: Vec<[f64; 3]>, min: [f64; 3], max: [f64; 3]) {
        for axis in 0..3 {
            points = clip_polygon(points, axis, min[axis], true);
            points = clip_polygon(points, axis, max[axis], false);
        }
        if points.len() < 3 {
            return;
        }
        for index in 1..points.len() - 1 {
            let triangle = [points[0], points[index], points[index + 1]];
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
    let mut crossings = Vec::with_capacity(4);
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
            crossings.push(std::array::from_fn(|axis| {
                a[axis] + (b[axis] - a[axis]) * fraction
            }));
        }
    }
    crossings.dedup_by(|left, right| {
        (0..3).all(|axis| (left[axis] - right[axis]).abs() <= DISTANCE_EPSILON)
    });
    if crossings.len() < 3 {
        return;
    }
    order_polygon(&mut crossings);
    orient_polygon_outward(&mut crossings, &tetra);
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
    polygon: Vec<[f64; 3]>,
    axis: usize,
    boundary: f64,
    keep_greater: bool,
) -> Vec<[f64; 3]> {
    if polygon.is_empty() {
        return polygon;
    }
    let inside = |point: [f64; 3]| {
        if keep_greater {
            point[axis] >= boundary - DISTANCE_EPSILON
        } else {
            point[axis] <= boundary + DISTANCE_EPSILON
        }
    };
    let mut output = Vec::with_capacity(polygon.len() + 1);
    let mut previous = *polygon.last().unwrap();
    let mut previous_inside = inside(previous);
    for current in polygon {
        let current_inside = inside(current);
        if current_inside != previous_inside {
            let fraction = ((boundary - previous[axis]) / (current[axis] - previous[axis]))
                .clamp(0.0, 1.0);
            output.push(std::array::from_fn(|component| {
                previous[component] + (current[component] - previous[component]) * fraction
            }));
        }
        if current_inside {
            output.push(current);
        }
        previous = current;
        previous_inside = current_inside;
    }
    output
}
