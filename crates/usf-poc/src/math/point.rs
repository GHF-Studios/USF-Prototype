use std::ops::{Add, Sub};

use super::Vec3;

/// A point in a three-dimensional Euclidean coordinate chart.
///
/// Points have locations, not directions: translating a point by a vector
/// produces another point, and subtracting two points produces a vector.
/// Units and physical roles are supplied by the owning content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point3(pub [f64; 3]);

impl Point3 {
    pub const ORIGIN: Self = Self([0.0; 3]);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self([x, y, z])
    }

    pub const fn x(self) -> f64 {
        self.0[0]
    }

    pub const fn y(self) -> f64 {
        self.0[1]
    }

    pub const fn z(self) -> f64 {
        self.0[2]
    }

    pub fn from_origin(self) -> Vec3 {
        Vec3(self.0)
    }

    pub fn is_finite(self) -> bool {
        self.0.iter().all(|coordinate| coordinate.is_finite())
    }

    pub fn distance_squared(self, other: Self) -> f64 {
        (self - other).squared_length()
    }

    pub fn distance(self, other: Self) -> f64 {
        (self - other).magnitude()
    }
}

impl Add<Vec3> for Point3 {
    type Output = Self;

    fn add(self, displacement: Vec3) -> Self::Output {
        Self(std::array::from_fn(|axis| {
            self.0[axis] + displacement.0[axis]
        }))
    }
}

impl Sub<Vec3> for Point3 {
    type Output = Self;

    fn sub(self, displacement: Vec3) -> Self::Output {
        Self(std::array::from_fn(|axis| {
            self.0[axis] - displacement.0[axis]
        }))
    }
}

impl Sub for Point3 {
    type Output = Vec3;

    fn sub(self, other: Self) -> Self::Output {
        Vec3(std::array::from_fn(|axis| self.0[axis] - other.0[axis]))
    }
}
