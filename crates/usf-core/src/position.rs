//! Finite spatial coordinates, independent of ECS and address storage.

use std::fmt;

use crate::Scale;

/// A finite position in a caller-specified scale and local coordinate frame.
/// The type does not imply membership in an address cell or a physical extent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalPosition([f64; 3]);

/// A coordinate operation would produce a non-finite position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonFinitePosition;

impl fmt::Display for NonFinitePosition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("local position must have three finite coordinates")
    }
}

impl std::error::Error for NonFinitePosition {}

impl LocalPosition {
    pub const ORIGIN: Self = Self([0.0; 3]);

    pub fn new(coordinates: [f64; 3]) -> Result<Self, NonFinitePosition> {
        if coordinates.iter().all(|coordinate| coordinate.is_finite()) {
            Ok(Self(coordinates))
        } else {
            Err(NonFinitePosition)
        }
    }

    pub const fn coordinates(self) -> [f64; 3] {
        self.0
    }

    /// Express this position in another scale's units, retaining the origin.
    /// Overflow is rejected. Ordinary floating-point rounding/underflow apply.
    pub fn at_scale(self, source: Scale, target: Scale) -> Result<Self, NonFinitePosition> {
        let factor = source.coordinate_factor_to(target);
        Self::new(self.0.map(|coordinate| coordinate * factor))
    }
}
