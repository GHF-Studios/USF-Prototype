use super::super::{Vec2, Vec3};

/// A half-space boundary in one coordinate chart.
///
/// `normal · point + offset >= 0` is the accepted side. The normal need not
/// be normalized; intersection tests use the same scale on distance and
/// support radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane3 {
    pub normal: Vec3,
    pub offset: f64,
}

impl Plane3 {
    pub fn from_coefficients(coefficients: [f64; 4]) -> Option<Self> {
        let plane = Self {
            normal: Vec3([coefficients[0], coefficients[1], coefficients[2]]),
            offset: coefficients[3],
        };
        plane.is_valid().then_some(plane)
    }

    pub fn is_valid(self) -> bool {
        self.normal.is_finite()
            && self.normal.squared_length().is_finite()
            && self.normal.squared_length() > 0.0
            && self.offset.is_finite()
    }

    pub fn evaluate(self, point: Vec3) -> f64 {
        self.normal.dot(point) + self.offset
    }
}

/// Convex view volume described by its inward-facing boundary planes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frustum3 {
    planes: Vec<Plane3>,
}

impl Frustum3 {
    pub fn new(planes: impl IntoIterator<Item = Plane3>) -> Option<Self> {
        let planes: Vec<_> = planes.into_iter().collect();
        planes
            .iter()
            .all(|plane| plane.is_valid())
            .then_some(Self { planes })
    }

    pub fn from_coefficients(planes: impl IntoIterator<Item = [f64; 4]>) -> Option<Self> {
        Self::new(
            planes
                .into_iter()
                .map(Plane3::from_coefficients)
                .collect::<Option<Vec<_>>>()?,
        )
    }

    pub fn is_valid(&self) -> bool {
        self.planes.iter().all(|plane| plane.is_valid())
    }

    pub fn planes(&self) -> &[Plane3] {
        &self.planes
    }
}

/// Orthonormal local x, y, and z axes expressed in a target coordinate system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis3(pub [Vec3; 3]);

impl Basis3 {
    pub const IDENTITY: Self = Self([
        Vec3([1.0, 0.0, 0.0]),
        Vec3([0.0, 1.0, 0.0]),
        Vec3([0.0, 0.0, 1.0]),
    ]);

    pub fn transform(self, local: Vec3) -> Vec3 {
        self.0[0]
            .scale(local.0[0])
            .add(self.0[1].scale(local.0[1]))
            .add(self.0[2].scale(local.0[2]))
    }

    pub fn rows(self) -> [[f64; 3]; 3] {
        std::array::from_fn(|row| std::array::from_fn(|column| self.0[column].0[row]))
    }

    pub fn is_orthonormal(self, tolerance: f64) -> bool {
        self.0.iter().all(|axis| axis.is_finite())
            && (0..3).all(|left| {
                (0..3).all(|right| {
                    let dot = self.0[left].dot(self.0[right]);
                    let expected = if left == right { 1.0 } else { 0.0 };
                    dot.is_finite() && (dot - expected).abs() <= tolerance
                })
            })
    }
}

/// Axis-aligned bounds in one local coordinate chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb3 {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb3 {
    pub fn is_valid(self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && (0..3).all(|axis| self.min.0[axis] <= self.max.0[axis])
    }

    pub fn contains(self, point: Vec3) -> bool {
        self.is_valid()
            && point.is_finite()
            && (0..3)
                .all(|axis| point.0[axis] >= self.min.0[axis] && point.0[axis] <= self.max.0[axis])
    }
}

/// A finite planar rectangle in one target chart with local x/y axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedRectangle3 {
    pub center: Vec3,
    pub half_extent: Vec2,
    pub basis_in_target: Basis3,
}

impl OrientedRectangle3 {
    pub fn is_valid(self) -> bool {
        self.center.is_finite()
            && self
                .half_extent
                .0
                .iter()
                .all(|extent| extent.is_finite() && *extent > 0.0)
            && self.basis_in_target.is_orthonormal(1.0e-9)
    }

    pub fn intersects_frustum(self, frustum: &Frustum3) -> bool {
        self.is_valid()
            && frustum.planes().iter().all(|plane| {
                let distance = plane.evaluate(self.center);
                let support = (0..2)
                    .map(|axis| {
                        plane.normal.dot(self.basis_in_target.0[axis]).abs()
                            * self.half_extent.0[axis]
                    })
                    .sum::<f64>();
                distance + support >= 0.0
            })
    }

    /// Add a mapping envelope around a surface. This gives chart navigation a
    /// bounded three-dimensional region without pretending the surface itself
    /// has physical thickness.
    pub fn with_depth(self, half_depth: f64) -> Option<OrientedBox3> {
        (self.is_valid() && half_depth.is_finite() && half_depth > 0.0).then_some(OrientedBox3 {
            center: self.center,
            half_extent: Vec3([self.half_extent.0[0], self.half_extent.0[1], half_depth]),
            basis_in_target: self.basis_in_target,
        })
    }
}

/// A positive-half-extent box with an orthonormal basis in its target chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedBox3 {
    pub center: Vec3,
    pub half_extent: Vec3,
    pub basis_in_target: Basis3,
}

impl OrientedBox3 {
    pub fn is_valid(self) -> bool {
        self.center.is_finite()
            && self.half_extent.is_finite()
            && self.half_extent.0.iter().all(|extent| *extent > 0.0)
            && self.basis_in_target.is_orthonormal(1.0e-9)
    }

    pub fn intersects_frustum(self, frustum: &Frustum3) -> bool {
        self.is_valid()
            && frustum.planes().iter().all(|plane| {
                let distance = plane.evaluate(self.center);
                let support = (0..3)
                    .map(|axis| {
                        plane.normal.dot(self.basis_in_target.0[axis]).abs()
                            * self.half_extent.0[axis]
                    })
                    .sum::<f64>();
                distance + support >= 0.0
            })
    }

    pub fn bounds(self) -> Option<Aabb3> {
        if !self.is_valid() {
            return None;
        }
        let extent = Vec3(std::array::from_fn(|axis| {
            (0..3)
                .map(|basis| {
                    self.basis_in_target.0[basis].0[axis].abs() * self.half_extent.0[basis]
                })
                .sum()
        }));
        let bounds = Aabb3 {
            min: self.center.subtract(extent),
            max: self.center.add(extent),
        };
        bounds.is_valid().then_some(bounds)
    }
}

/// A cuboid in one local chart. It is geometric data only; physical meaning
/// such as density belongs to authored simulation content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cuboid3 {
    pub center: Vec3,
    pub half_extent: Vec3,
}

impl Cuboid3 {
    pub fn is_valid(self) -> bool {
        self.center.is_finite()
            && self.half_extent.is_finite()
            && self.half_extent.0.iter().all(|extent| *extent > 0.0)
    }

    pub fn contains(self, point: Vec3) -> bool {
        self.is_valid()
            && point.is_finite()
            && (0..3)
                .all(|axis| (point.0[axis] - self.center.0[axis]).abs() <= self.half_extent.0[axis])
    }

    pub fn bounds(self) -> Option<Aabb3> {
        if !self.is_valid() {
            return None;
        }
        let bounds = Aabb3 {
            min: self.center.subtract(self.half_extent),
            max: self.center.add(self.half_extent),
        };
        bounds.is_valid().then_some(bounds)
    }

    pub fn mesh(self) -> Option<TriangleMesh3> {
        if !self.is_valid() {
            return None;
        }
        let mesh = {
            let [x, y, z] = self.half_extent.0;
            let [cx, cy, cz] = self.center.0;
            let vertices = [
                [cx - x, cy - y, cz - z],
                [cx + x, cy - y, cz - z],
                [cx + x, cy + y, cz - z],
                [cx - x, cy + y, cz - z],
                [cx - x, cy - y, cz + z],
                [cx + x, cy - y, cz + z],
                [cx + x, cy + y, cz + z],
                [cx - x, cy + y, cz + z],
            ]
            .map(Vec3);
            TriangleMesh3 {
                vertices: vertices.to_vec(),
                triangles: vec![
                    [0, 2, 1],
                    [0, 3, 2],
                    [4, 5, 6],
                    [4, 6, 7],
                    [0, 1, 5],
                    [0, 5, 4],
                    [1, 2, 6],
                    [1, 6, 5],
                    [2, 3, 7],
                    [2, 7, 6],
                    [3, 0, 4],
                    [3, 4, 7],
                ],
            }
        };
        mesh.vertices
            .iter()
            .all(|vertex| vertex.is_finite())
            .then_some(mesh)
    }
}

/// A sphere in one local chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere3 {
    pub center: Vec3,
    pub radius: f64,
}

impl Sphere3 {
    pub fn is_valid(self) -> bool {
        self.center.is_finite()
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.radius.powi(2).is_finite()
    }

    pub fn contains(self, point: Vec3) -> bool {
        self.is_valid()
            && point.is_finite()
            && point.subtract(self.center).squared_length() <= self.radius * self.radius
    }

    pub fn bounds(self) -> Option<Aabb3> {
        if !self.is_valid() {
            return None;
        }
        let radius = Vec3([self.radius; 3]);
        let bounds = Aabb3 {
            min: self.center.subtract(radius),
            max: self.center.add(radius),
        };
        bounds.is_valid().then_some(bounds)
    }
}

/// Triangle mesh data produced by geometry algorithms and consumed by a
/// renderer or other representation. It carries no rendering policy.
#[derive(Clone, Debug, PartialEq)]
pub struct TriangleMesh3 {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

impl TriangleMesh3 {
    /// A quad in the local XY plane, centered at the origin.
    pub fn quad(half_extent: Vec2) -> Option<Self> {
        half_extent
            .0
            .iter()
            .all(|extent| extent.is_finite() && *extent > 0.0)
            .then(|| {
                let [x, y] = half_extent.0;
                Self {
                    vertices: vec![
                        Vec3([-x, -y, 0.0]),
                        Vec3([x, -y, 0.0]),
                        Vec3([x, y, 0.0]),
                        Vec3([-x, y, 0.0]),
                    ],
                    triangles: vec![[0, 1, 2], [0, 2, 3]],
                }
            })
    }

    pub fn is_valid(&self) -> bool {
        self.vertices.iter().all(|vertex| vertex.is_finite())
            && self
                .triangles
                .iter()
                .flatten()
                .all(|index| usize::try_from(*index).is_ok_and(|index| index < self.vertices.len()))
    }
}
