use super::super::{Point3, Vec3};

/// Axis-aligned bounds in one local coordinate chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb3 {
    pub min: Point3,
    pub max: Point3,
}

impl Aabb3 {
    pub fn from_points(points: impl IntoIterator<Item = Point3>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = points.next()?;
        if !first.is_finite() {
            return None;
        }
        let mut bounds = Self {
            min: first,
            max: first,
        };
        for point in points {
            if !point.is_finite() {
                return None;
            }
            bounds.min = Point3(std::array::from_fn(|axis| {
                bounds.min.0[axis].min(point.0[axis])
            }));
            bounds.max = Point3(std::array::from_fn(|axis| {
                bounds.max.0[axis].max(point.0[axis])
            }));
        }
        Some(bounds)
    }

    pub fn from_center_half_extent(center: Point3, half_extent: Vec3) -> Option<Self> {
        if !center.is_finite()
            || !half_extent.is_finite()
            || half_extent.0.iter().any(|extent| *extent < 0.0)
        {
            return None;
        }
        let bounds = Self {
            min: center - half_extent,
            max: center + half_extent,
        };
        bounds.is_valid().then_some(bounds)
    }

    pub fn center(self) -> Option<Point3> {
        self.is_valid().then(|| {
            Point3(std::array::from_fn(|axis| {
                self.min.0[axis] * 0.5 + self.max.0[axis] * 0.5
            }))
        })
    }

    pub fn half_extent(self) -> Option<Vec3> {
        self.is_valid().then(|| {
            Vec3(std::array::from_fn(|axis| {
                self.max.0[axis] * 0.5 - self.min.0[axis] * 0.5
            }))
        })
    }

    pub fn squared_distance_to_point(self, point: Point3) -> Option<f64> {
        if !self.is_valid() || !point.is_finite() {
            return None;
        }
        let mut distance_squared = 0.0;
        for axis in 0..3 {
            let offset = (point.0[axis] - self.max.0[axis])
                .max(self.min.0[axis] - point.0[axis])
                .max(0.0);
            distance_squared += offset * offset;
        }
        distance_squared.is_finite().then_some(distance_squared)
    }

    pub fn is_valid(self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && (0..3).all(|axis| self.min.0[axis] <= self.max.0[axis])
    }

    pub fn contains(self, point: Point3) -> bool {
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
            min: Point3(std::array::from_fn(|axis| {
                self.min.0[axis].max(other.min.0[axis])
            })),
            max: Point3(std::array::from_fn(|axis| {
                self.max.0[axis].min(other.max.0[axis])
            })),
        })
    }

    pub fn union(self, other: Self) -> Option<Self> {
        (self.is_valid() && other.is_valid()).then(|| Self {
            min: Point3(std::array::from_fn(|axis| {
                self.min.0[axis].min(other.min.0[axis])
            })),
            max: Point3(std::array::from_fn(|axis| {
                self.max.0[axis].max(other.max.0[axis])
            })),
        })
    }
}
