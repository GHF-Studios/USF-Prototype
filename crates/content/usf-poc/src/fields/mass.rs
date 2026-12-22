use crate::gravity::{GravityError, Vec3};
use usf_core::field::FieldRead;

/// A mass Field that can identify the source locations relevant to its
/// samples. The gravity Kernel consumes this contract, not PointMass state or
/// the Field's storage representation.
pub trait MassSourceField: FieldRead<Address = Vec3, Value = f64, Error = GravityError> {
    fn source_positions(&self) -> Vec<Vec3>;
}

/// A POC mass contribution projected from whatever content supplies the Field.
/// Identity, velocity, and other Phenomenon state do not belong to this input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassSource {
    pub position: Vec3,
    pub mass: f64,
}

/// Exact point-source mass measure, not a continuous density or stored grid.
/// Coincident sources contribute their summed mass; other positions read zero.
pub struct MassField {
    sources: Vec<MassSource>,
}
impl MassField {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "mass";

    pub fn new(sources: Vec<MassSource>) -> Result<Self, GravityError> {
        if sources.iter().any(|source| {
            !source.position.is_finite() || !source.mass.is_finite() || source.mass < 0.0
        }) {
            return Err(GravityError::InvalidMassSource);
        }
        Ok(Self { sources })
    }
}

impl MassSourceField for MassField {
    fn source_positions(&self) -> Vec<Vec3> {
        // Return each contributed address once, preserving first occurrence.
        // Coincident contributions share one sample.
        let mut positions = Vec::new();
        for source in &self.sources {
            if !positions.contains(&source.position) {
                positions.push(source.position);
            }
        }
        positions
    }
}

impl FieldRead for MassField {
    type Address = Vec3;
    type Value = f64;
    type Error = GravityError;
    fn sample(&self, position: &Vec3) -> Result<Option<f64>, GravityError> {
        if !position.is_finite() {
            return Err(GravityError::InvalidSamplePosition);
        }
        let mass: f64 = self
            .sources
            .iter()
            .filter(|source| source.position == *position)
            .map(|source| source.mass)
            .sum();
        if mass.is_finite() {
            // Preserve a canonical scalar zero for empty contributions and
            // signed-zero source values; absence remains `Ok(None)`.
            Ok(Some(if mass == 0.0 { 0.0 } else { mass }))
        } else {
            Err(GravityError::NumericalOverflow)
        }
    }
}
