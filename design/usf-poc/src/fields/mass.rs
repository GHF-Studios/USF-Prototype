use crate::{
    gravity::{validate_bodies, GravityError, Vec3},
    phenomena::PointMass,
};
use usf::field::FieldRead;

/// Exact point-source mass measure, not a continuous density or stored grid.
/// Coincident Phenomena contribute their summed mass; other positions read zero.
pub struct MassField<'a> {
    sources: &'a [PointMass],
}
impl<'a> MassField<'a> {
    pub fn new(sources: &'a [PointMass]) -> Result<Self, GravityError> {
        validate_bodies(sources)?;
        Ok(Self { sources })
    }
}
impl FieldRead for MassField<'_> {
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
            .filter(|body| body.position == *position)
            .map(|body| body.mass)
            .sum();
        if mass.is_finite() {
            Ok(Some(mass))
        } else {
            Err(GravityError::NumericalOverflow)
        }
    }
}
