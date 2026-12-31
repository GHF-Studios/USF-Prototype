//! Structured engine addresses and bounded child-cell coordinate rebasing.

use std::fmt;

use crate::{LocalPosition, Scale};

/// One child of a cell's 10 × 10 × 10 subdivision.
/// Digits are per axis in 0..10; they are address coordinates, not physical size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChildCell([u8; 3]);

/// A position is outside the half-open address cell `[0, 1)` on some axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutsideAddressCell;

impl fmt::Display for OutsideAddressCell {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("address-cell coordinates must be in [0, 1) on every axis")
    }
}

impl std::error::Error for OutsideAddressCell {}

impl ChildCell {
    pub const fn new(digits: [u8; 3]) -> Option<Self> {
        if digits[0] < Scale::RADIX && digits[1] < Scale::RADIX && digits[2] < Scale::RADIX {
            Some(Self(digits))
        } else {
            None
        }
    }

    pub const fn digits(self) -> [u8; 3] {
        self.0
    }

    /// Select the child containing `parent` and rebase into that child's frame.
    /// For each axis: digit = floor(10 * parent), local = 10 * parent − digit.
    /// Inputs and results use `[0, 1)`; exact boundaries belong to the child
    /// on the positive side. A caller must separately ensure a finer scale exists.
    pub fn select(parent: LocalPosition) -> Result<(Self, LocalPosition), OutsideAddressCell> {
        let coordinates = cell_coordinates(parent)?;
        let scaled = coordinates.map(|coordinate| coordinate * f64::from(Scale::RADIX));
        let digits = scaled.map(|coordinate| coordinate.floor() as u8);
        let local = std::array::from_fn(|axis| scaled[axis] - f64::from(digits[axis]));
        Ok((
            Self(digits),
            LocalPosition::new(local).expect("bounded cell coordinates"),
        ))
    }

    /// Inverse origin rebase: parent = (digit + local) / 10 on each axis.
    /// Floating-point round trips are approximate. If rounding reaches the
    /// next child's boundary, step to representable values inside this child.
    pub fn to_parent(self, local: LocalPosition) -> Result<LocalPosition, OutsideAddressCell> {
        let coordinates = cell_coordinates(local)?;
        let parent = std::array::from_fn(|axis| {
            let mut value = (f64::from(self.0[axis]) + coordinates[axis]) / f64::from(Scale::RADIX);
            // Addition/division can round a value just below a child edge
            // onto that edge. Keep the reconstructed position in this child,
            // including when selection's multiplication rounds upward.
            while (value * f64::from(Scale::RADIX)).floor() as u8 > self.0[axis] {
                value = f64::from_bits(value.to_bits() - 1);
            }
            value
        });
        Ok(LocalPosition::new(parent).expect("bounded cell coordinates"))
    }
}

fn cell_coordinates(position: LocalPosition) -> Result<[f64; 3], OutsideAddressCell> {
    let coordinates = position.coordinates();
    if coordinates
        .iter()
        .all(|coordinate| (0.0..1.0).contains(coordinate))
    {
        Ok(coordinates)
    } else {
        Err(OutsideAddressCell)
    }
}

/// A selected nested path from one root scale toward finer scales.
/// Root placement/identity belongs to the engine using this address. This is
/// not a global coordinate or Phenomenon identity, and contains no ECS handles.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScalePathAddress {
    root_scale: Scale,
    path: Vec<ChildCell>,
}

impl ScalePathAddress {
    pub const fn root(root_scale: Scale) -> Self {
        Self {
            root_scale,
            path: Vec::new(),
        }
    }

    pub const fn root_scale(&self) -> Scale {
        self.root_scale
    }

    pub fn scale(&self) -> Scale {
        Scale::new(self.root_scale.exponent() - self.path.len() as i8)
            .expect("address path stays within the fixed ladder")
    }

    pub fn path(&self) -> &[ChildCell] {
        &self.path
    }

    /// Extend by one finer cell, or return None at S−35.
    pub fn child(&self, cell: ChildCell) -> Option<Self> {
        self.scale().finer()?;
        let mut child = self.clone();
        child.path.push(cell);
        Some(child)
    }

    /// Remove one cell; a root address has no parent in this path.
    pub fn parent(&self) -> Option<Self> {
        let mut parent = self.clone();
        parent.path.pop()?;
        Some(parent)
    }
}
