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

impl fmt::Display for ScalePathAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.root_scale)?;
        if self.root_cell != [0; 3] {
            write!(
                formatter,
                "@{},{},{}",
                self.root_cell[0], self.root_cell[1], self.root_cell[2]
            )?;
        }
        for cell in &self.path {
            let digits = cell.digits();
            write!(formatter, "/{}{}{}", digits[0], digits[1], digits[2])?;
        }
        Ok(())
    }
}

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
    /// Child d owns `[d/10, (d+1)/10)`, with boundaries represented as `f64`.
    /// Compare before multiplying, so rounding cannot select a neighboring cell.
    /// Local coordinates are `(parent - d/10) * 10`, rounded inside `[0, 1)`.
    /// A caller must separately ensure a finer scale exists.
    pub fn select(parent: LocalPosition) -> Result<(Self, LocalPosition), OutsideAddressCell> {
        let coordinates = cell_coordinates(parent)?;
        let digits = coordinates.map(|coordinate| {
            let mut digit = 0;
            while digit + 1 < Scale::RADIX && coordinate >= child_boundary(digit + 1) {
                digit += 1;
            }
            digit
        });
        let local = std::array::from_fn(|axis| {
            let value =
                (coordinates[axis] - child_boundary(digits[axis])) * f64::from(Scale::RADIX);
            value.min(f64::from_bits(1.0_f64.to_bits() - 1))
        });
        Ok((
            Self(digits),
            LocalPosition::new(local).expect("bounded cell coordinates"),
        ))
    }

    /// Inverse origin rebase: parent = d/10 + local/10 on each axis.
    /// Floating-point round trips are approximate. Clamp rounding to the
    /// addressed child's half-open interval using the same represented bounds.
    pub fn to_parent(self, local: LocalPosition) -> Result<LocalPosition, OutsideAddressCell> {
        let coordinates = cell_coordinates(local)?;
        let parent = std::array::from_fn(|axis| {
            let lower = child_boundary(self.0[axis]);
            let upper = child_boundary(self.0[axis] + 1);
            let value = lower + coordinates[axis] / f64::from(Scale::RADIX);
            value.clamp(lower, f64::from_bits(upper.to_bits() - 1))
        });
        Ok(LocalPosition::new(parent).expect("bounded cell coordinates"))
    }
}

fn child_boundary(digit: u8) -> f64 {
    f64::from(digit) / f64::from(Scale::RADIX)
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

/// A selected nested path from one root scale toward finer scales. The root
/// cell locates the path in a root chart; the engine still owns the meaning
/// and identity of that chart. This is not a flattened global coordinate or
/// Phenomenon identity, and contains no ECS handles.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScalePathAddress {
    root_scale: Scale,
    root_cell: [i64; 3],
    path: Vec<ChildCell>,
}

impl ScalePathAddress {
    pub const fn root(root_scale: Scale) -> Self {
        Self {
            root_scale,
            root_cell: [0; 3],
            path: Vec::new(),
        }
    }

    /// Address a root-scale unit cell in the integer root chart.
    pub const fn root_at(root_scale: Scale, root_cell: [i64; 3]) -> Self {
        Self {
            root_scale,
            root_cell,
            path: Vec::new(),
        }
    }

    pub const fn root_scale(&self) -> Scale {
        self.root_scale
    }

    /// Integer root-chart cell containing every child cell in this path.
    pub const fn root_cell(&self) -> [i64; 3] {
        self.root_cell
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

/// A point in one addressed scale-local chart.
///
/// The root cell and each child digit preserve the large-scale location while
/// `local` stays in `[0, 1)` on every axis. This is a hierarchical coordinate,
/// not a flattened canonical-unit number.
#[derive(Clone, Debug, PartialEq)]
pub struct AddressedPosition {
    address: ScalePathAddress,
    local: LocalPosition,
}

impl AddressedPosition {
    pub fn new(
        address: ScalePathAddress,
        local: LocalPosition,
    ) -> Result<Self, OutsideAddressCell> {
        cell_coordinates(local)?;
        Ok(Self { address, local })
    }

    pub fn root(
        root_scale: Scale,
        root_cell: [i64; 3],
        local: LocalPosition,
    ) -> Result<Self, OutsideAddressCell> {
        Self::new(ScalePathAddress::root_at(root_scale, root_cell), local)
    }

    pub const fn address(&self) -> &ScalePathAddress {
        &self.address
    }

    pub const fn local(&self) -> LocalPosition {
        self.local
    }

    pub fn scale(&self) -> Scale {
        self.address.scale()
    }

    /// Re-express the same point in an ancestor or descendant chart.
    pub fn at_scale(&self, target: Scale) -> Result<Self, OutsideAddressCell> {
        let mut result = self.clone();
        while result.scale().exponent() < target.exponent() {
            let Some(cell) = result.address.path().last().copied() else {
                return Err(OutsideAddressCell);
            };
            result.local = cell.to_parent(result.local)?;
            result.address = result.address.parent().expect("path has a final cell");
        }
        while result.scale().exponent() > target.exponent() {
            let (cell, local) = ChildCell::select(result.local)?;
            result.address = result.address.child(cell).ok_or(OutsideAddressCell)?;
            result.local = local;
        }
        Ok(result)
    }

    /// Move in this chart, carrying across child digits and root cells instead
    /// of allowing a scale-local float to grow without bound.
    pub fn translate(&mut self, delta: [f64; 3]) -> Result<(), AddressedPositionError> {
        if delta.iter().any(|value| !value.is_finite()) {
            return Err(AddressedPositionError::NonFinite);
        }
        let mut local = self.local.coordinates();
        let mut root_cell = self.address.root_cell;
        let mut path = self.address.path.clone();
        for axis in 0..3 {
            let moved = local[axis] + delta[axis];
            if !moved.is_finite() {
                return Err(AddressedPositionError::NonFinite);
            }
            let whole = moved.floor();
            if whole < i64::MIN as f64 || whole >= -(i64::MIN as f64) {
                return Err(AddressedPositionError::RootCellOverflow);
            }
            let mut carry = whole as i128;
            for cell in path.iter_mut().rev() {
                let mut digits = cell.digits();
                let total = i128::from(digits[axis]) + carry;
                digits[axis] = total.rem_euclid(i128::from(Scale::RADIX)) as u8;
                carry = total.div_euclid(i128::from(Scale::RADIX));
                *cell = ChildCell::new(digits).expect("normalized child digits");
            }
            let root_delta =
                i64::try_from(carry).map_err(|_| AddressedPositionError::RootCellOverflow)?;
            root_cell[axis] = root_cell[axis]
                .checked_add(root_delta)
                .ok_or(AddressedPositionError::RootCellOverflow)?;
            local[axis] = moved - whole;
        }
        self.address.root_cell = root_cell;
        self.address.path = path;
        self.local = LocalPosition::new(local).map_err(|_| AddressedPositionError::NonFinite)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressedPositionError {
    NonFinite,
    RootCellOverflow,
}

impl fmt::Display for AddressedPositionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => formatter.write_str("addressed position movement is non-finite"),
            Self::RootCellOverflow => {
                formatter.write_str("addressed position root cell overflowed")
            }
        }
    }
}

impl std::error::Error for AddressedPositionError {}
