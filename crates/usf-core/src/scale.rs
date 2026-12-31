//! The fixed spatial scale ladder used by the cube proof.

use std::fmt;

/// One of 71 spatial scales, from S−35 (finest) through S+35 (coarsest).
/// Larger exponents mean larger spatial units; this is not physical extent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Scale(i8);

impl Scale {
    pub const FINEST: Self = Self(-35);
    pub const COARSEST: Self = Self(35);
    pub const ZERO: Self = Self(0);
    pub const COUNT: usize = 71;
    pub const RADIX: u8 = 10;

    pub const fn new(exponent: i8) -> Option<Self> {
        if exponent >= -35 && exponent <= 35 {
            Some(Self(exponent))
        } else {
            None
        }
    }

    pub const fn exponent(self) -> i8 {
        self.0
    }

    pub const fn finer(self) -> Option<Self> {
        Self::new(self.0 - 1)
    }

    pub const fn coarser(self) -> Option<Self> {
        Self::new(self.0 + 1)
    }

    /// Multiply coordinates by this factor to express the same displacement
    /// in `target` units, with the same origin. One step finer multiplies by 10;
    /// one step coarser divides by 10. This does not rebase an address origin.
    pub fn coordinate_factor_to(self, target: Self) -> f64 {
        10.0_f64.powi(i32::from(self.0) - i32::from(target.0))
    }
}

impl fmt::Display for Scale {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "S{:+}", self.0)
    }
}
