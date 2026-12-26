//! Minimal POC-local math values shared by its authored content.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3(pub [f64; 3]);

impl Vec3 {
    pub(crate) fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] + other.0[axis]))
    }

    pub(crate) fn subtract(self, other: Self) -> Self {
        Self(std::array::from_fn(|axis| self.0[axis] - other.0[axis]))
    }

    pub(crate) fn scale(self, factor: f64) -> Self {
        Self(self.0.map(|axis| axis * factor))
    }

    pub(crate) fn squared_length(self) -> f64 {
        self.0.iter().map(|axis| axis * axis).sum()
    }

    pub(crate) fn is_finite(self) -> bool {
        self.0.iter().all(|axis| axis.is_finite())
    }

    pub fn magnitude(self) -> f64 {
        self.squared_length().sqrt()
    }
}
