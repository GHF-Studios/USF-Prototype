use super::super::{Vec2, Vec3};
use super::{Aabb3, Basis3, Frustum3, TriangleMesh3};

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

    pub fn intersects_frustum(self, frustum: &Frustum3) -> bool {
        self.is_valid()
            && frustum
                .planes()
                .iter()
                .all(|plane| plane.intersects_sphere(self.center, self.radius))
    }
}
