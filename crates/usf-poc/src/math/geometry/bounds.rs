use super::super::Vec3;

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
