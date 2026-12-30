use super::super::{Point3, Vec2};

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

    pub fn is_valid(&self) -> bool {
        self.vertices.iter().all(|vertex| vertex.is_finite())
            && self
                .triangles
                .iter()
                .flatten()
                .all(|index| usize::try_from(*index).is_ok_and(|index| index < self.vertices.len()))
    }
}
