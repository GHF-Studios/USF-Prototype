use crate::gravity::{GravityError, Vec3};
use usf_core::field::FieldRead;

/// Computed vector Field built by the POC Kernel from scalar point-source samples.
/// Owned source samples are private evaluation data, never a canonical grid.
pub struct GravitationalField {
    pub(crate) sources: Vec<(Vec3, f64)>,
    pub(crate) gravitational_constant: f64,
    pub(crate) softening: Option<f64>,
}
impl GravitationalField {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "gravity-acceleration";
    /// Authored Field dependencies represented by this computed Field.
    pub const SOURCE_FIELD_IDS: &'static [&'static str] =
        &[crate::fields::mass::MassField::DEFINITION_ID];

    pub fn sample(&self, position: Vec3) -> Result<Vec3, GravityError> {
        if !position.is_finite() {
            return Err(GravityError::InvalidSamplePosition);
        }
        self.sources
            .iter()
            .try_fold(Vec3([0.0; 3]), |total, (source, mass)| {
                let displacement = source.subtract(position);
                let mut distance_squared = displacement.squared_length();
                if !distance_squared.is_finite() {
                    return Err(GravityError::NumericalOverflow);
                }
                if let Some(softening) = self.softening {
                    distance_squared += softening * softening;
                } else if distance_squared <= 1.0e-24 {
                    return Err(GravityError::SingularUnsoftenedSample);
                }
                let scale = self.gravitational_constant * mass / distance_squared.powf(1.5);
                let next = total.add(displacement.scale(scale));
                if distance_squared.is_finite() && next.is_finite() {
                    Ok(next)
                } else {
                    Err(GravityError::NumericalOverflow)
                }
            })
    }
}
impl FieldRead for GravitationalField {
    type Address = Vec3;
    type Value = Vec3;
    type Error = GravityError;
    fn sample(&self, address: &Vec3) -> Result<Option<Vec3>, GravityError> {
        self.sample(*address).map(Some)
    }
}
