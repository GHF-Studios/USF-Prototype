//! Reusable geometry values and clipped-volume mesh projection.
use usf_core::{LocalPosition, Scale};
use usf_ecs::Component;

/// Authored physical geometry, distinct from an address-cell partition.
#[derive(Clone, Copy, Debug)]
pub struct CubeGeometry {
    pub scale: Scale,
    pub center: LocalPosition,
    pub half_extent: f64,
}

/// Axis-aligned local bounds. The engine clips these when selecting subvolumes.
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

impl CubeGeometry {
    pub(crate) fn bounds(self) -> Option<GeometryBounds> {
        if !self.half_extent.is_finite() || self.half_extent <= 0.0 {
            return None;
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
}

/// Mesh of the local solid subvolume. Each pair of triangles is one face in
/// order −X,+X,−Y,+Y,−Z,+Z. False marks a cell cut, not a physical cube surface.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct GeometryMesh {
    pub vertices: [[f64; 3]; 8],
    pub triangles: [[u32; 3]; 12],
    pub exterior_faces: [bool; 6],
}

impl GeometryMesh {
    pub(crate) fn from_bounds(bounds: GeometryBounds, exterior_faces: [bool; 6]) -> Self {
        let vertices = std::array::from_fn(|index| {
            std::array::from_fn(|axis| {
                if index & (1 << axis) == 0 {
                    bounds.min[axis]
                } else {
                    bounds.max[axis]
                }
            })
        });
        Self {
            vertices,
            triangles: [
                [0, 4, 6],
                [0, 6, 2],
                [1, 3, 7],
                [1, 7, 5],
                [0, 1, 5],
                [0, 5, 4],
                [2, 6, 7],
                [2, 7, 3],
                [0, 2, 3],
                [0, 3, 1],
                [4, 5, 7],
                [4, 7, 6],
            ],
            exterior_faces,
        }
    }
}
