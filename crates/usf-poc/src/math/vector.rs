use std::ops::{Add, Div, Mul, Sub};

/// A two-dimensional Euclidean vector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2(pub [f64; 2]);

impl Vec2 {
    pub const ZERO: Self = Self([0.0; 2]);

    pub fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] + other.0[axis]))
    }

    pub fn subtract(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] - other.0[axis]))
    }

    pub fn scale(self, factor: f64) -> Self {
        Self(self.0.map(|axis| axis * factor))
    }

    pub fn dot(self, other: Self) -> f64 {
        self.0[0] * other.0[0] + self.0[1] * other.0[1]
    }

    pub fn squared_length(self) -> f64 {
        self.dot(self)
    }

    pub fn magnitude(self) -> f64 {
        self.0[0].hypot(self.0[1])
    }

    pub fn normalized(self) -> Option<Self> {
        let scale = self.0[0].abs().max(self.0[1].abs());
        (scale.is_finite() && scale > 0.0).then(|| {
            let scaled = Self(self.0.map(|axis| axis / scale));
            scaled.scale(1.0 / scaled.magnitude())
        })
    }

    pub fn distance_squared(self, other: Self) -> f64 {
        (self - other).squared_length()
    }

    pub fn distance(self, other: Self) -> f64 {
        (self - other).magnitude()
    }

    pub fn is_finite(self) -> bool {
        self.0.iter().all(|axis| axis.is_finite())
    }
}

impl Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        self.add(rhs)
    }
}

impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        self.subtract(rhs)
    }
}

impl Mul<f64> for Vec2 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self::Output {
        self.scale(rhs)
    }
}

impl Div<f64> for Vec2 {
    type Output = Self;
    fn div(self, rhs: f64) -> Self::Output {
        self.scale(1.0 / rhs)
    }
}

/// A three-dimensional vector in the POC's bounded local numeric space.
///
/// Units and physical interpretation are supplied by the owning content; this
/// type only defines Euclidean vector operations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3(pub [f64; 3]);

impl Vec3 {
    pub const ZERO: Self = Self([0.0; 3]);

    pub fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] + other.0[axis]))
    }

    pub fn subtract(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] - other.0[axis]))
    }

    pub fn scale(self, factor: f64) -> Self {
        Self(self.0.map(|axis| axis * factor))
    }

    pub fn dot(self, other: Self) -> f64 {
        (0..3).map(|axis| self.0[axis] * other.0[axis]).sum()
    }

    pub fn cross(self, other: Self) -> Self {
        Self([
            self.0[1] * other.0[2] - self.0[2] * other.0[1],
            self.0[2] * other.0[0] - self.0[0] * other.0[2],
            self.0[0] * other.0[1] - self.0[1] * other.0[0],
        ])
    }

    pub fn squared_length(self) -> f64 {
        self.dot(self)
    }

    pub fn magnitude(self) -> f64 {
        self.0[0].hypot(self.0[1]).hypot(self.0[2])
    }

    pub fn normalized(self) -> Option<Self> {
        let scale = self.0.iter().map(|axis| axis.abs()).fold(0.0, f64::max);
        (scale.is_finite() && scale > 0.0).then(|| {
            let scaled = Self(self.0.map(|axis| axis / scale));
            scaled.scale(1.0 / scaled.magnitude())
        })
    }

    pub fn distance_squared(self, other: Self) -> f64 {
        (self - other).squared_length()
    }

    pub fn distance(self, other: Self) -> f64 {
        (self - other).magnitude()
    }

    pub fn is_finite(self) -> bool {
        self.0.iter().all(|axis| axis.is_finite())
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        self.add(rhs)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        self.subtract(rhs)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self::Output {
        self.scale(rhs)
    }
}

impl Div<f64> for Vec3 {
    type Output = Self;
    fn div(self, rhs: f64) -> Self::Output {
        self.scale(1.0 / rhs)
    }
}
