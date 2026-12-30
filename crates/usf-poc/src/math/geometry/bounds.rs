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

    pub fn intersects(self, other: Self) -> bool {
        self.is_valid()
            && other.is_valid()
            && (0..3).all(|axis| {
                self.min.0[axis] <= other.max.0[axis] && other.min.0[axis] <= self.max.0[axis]
            })
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        self.intersects(other).then(|| Self {
            min: Vec3(std::array::from_fn(|axis| {
                self.min.0[axis].max(other.min.0[axis])
            })),
            max: Vec3(std::array::from_fn(|axis| {
                self.max.0[axis].min(other.max.0[axis])
            })),
        })
    }

    pub fn union(self, other: Self) -> Option<Self> {
        (self.is_valid() && other.is_valid()).then(|| Self {
            min: Vec3(std::array::from_fn(|axis| {
                self.min.0[axis].min(other.min.0[axis])
            })),
            max: Vec3(std::array::from_fn(|axis| {
                self.max.0[axis].max(other.max.0[axis])
            })),
        })
    }
}
