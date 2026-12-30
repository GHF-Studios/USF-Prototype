use super::super::{Point3, Vec2};
use super::Aabb3;

/// Triangle mesh data produced by geometry algorithms and consumed by a
/// renderer or other representation. It carries no rendering policy.
#[derive(Clone, Debug, PartialEq)]
pub struct TriangleMesh3 {
    pub vertices: Vec<Point3>,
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
                        Point3([-x, -y, 0.0]),
                        Point3([x, -y, 0.0]),
                        Point3([x, y, 0.0]),
                        Point3([-x, y, 0.0]),
                    ],
                    triangles: vec![[0, 1, 2], [0, 2, 3]],
                }
            })
    }

    /// Closed cuboid mesh whose vertices come directly from shared bounds.
    /// Adjacent partitions can reuse the same endpoint values without first
    /// converting through center/half-extent and reconstructing the edges.
    pub fn cuboid(bounds: Aabb3) -> Option<Self> {
        if !bounds.is_valid() || (0..3).any(|axis| bounds.min.0[axis] >= bounds.max.0[axis]) {
            return None;
        }
        let [x0, y0, z0] = bounds.min.0;
        let [x1, y1, z1] = bounds.max.0;
        Some(Self {
            vertices: vec![
                Point3([x0, y0, z0]),
                Point3([x1, y0, z0]),
                Point3([x1, y1, z0]),
                Point3([x0, y1, z0]),
                Point3([x0, y0, z1]),
                Point3([x1, y0, z1]),
                Point3([x1, y1, z1]),
                Point3([x0, y1, z1]),
            ],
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
