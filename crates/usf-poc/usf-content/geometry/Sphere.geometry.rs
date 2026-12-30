use crate::math::{geometry::Sphere3, Point3};

/// A local spherical shape. Position is a chart-local center; radius is a
/// geometric extent and carries no mass or density by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphereGeometry {
    pub center: Point3,
    pub radius: f64,
}

impl SphereGeometry {
    pub fn primitive(self) -> Sphere3 {
        Sphere3 {
            center: self.center,
            radius: self.radius,
        }
    }

    pub fn is_valid(self) -> bool {
        self.primitive().is_valid()
    }

    pub fn contains(self, point: Point3) -> bool {
        self.primitive().contains(point)
    }
}
