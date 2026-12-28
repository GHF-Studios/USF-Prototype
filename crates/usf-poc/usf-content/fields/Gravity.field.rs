use crate::{
    math::Vec3, usf_content::fields::mass::MassContribution,
    usf_content::kernels::gravity::GravityError,
};
use usf_core::definition::{FieldDefinition, FieldDefinitionKind};
use usf_core::field::FieldRead;

/// Computed vector Field built from the Mass Field's identified spherical
/// procedures. No sampled grid is required.
#[derive(Clone)]
pub struct GravitationalField {
    /// Durable root contribution for a universe with no mass procedures.
    pub(crate) baseline_acceleration: Vec3,
    pub(crate) contributions: Vec<MassContribution>,
    pub(crate) gravitational_constant: f64,
    pub(crate) softening: Option<f64>,
}
impl GravitationalField {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "gravity-acceleration";
    /// Authored Field dependencies represented by this computed Field.
    pub const SOURCE_FIELD_IDS: &'static [&'static str] =
        &[crate::usf_content::fields::mass::MassField::DEFINITION_ID];

    pub fn baseline_acceleration(&self) -> Vec3 {
        self.baseline_acceleration
    }

    /// Rust-authored description of this computed Field, beside its sampling
    /// behavior and source representation.
    pub fn definition() -> FieldDefinition {
        FieldDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Gravitational acceleration".into(),
            rust_type: std::any::type_name::<Self>().into(),
            address_type: std::any::type_name::<Vec3>().into(),
            value_type: std::any::type_name::<Vec3>().into(),
            description: "Continuous acceleration Field with a zero-acceleration root baseline, derived from uniform spherical mass procedures; optional numerical softening is applied in N-body mode.".into(),
            kind: FieldDefinitionKind::Computed,
            source_field_ids: Self::SOURCE_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
        }
    }

    pub fn sample(&self, position: Vec3) -> Result<Vec3, GravityError> {
        if !position.is_finite() {
            return Err(GravityError::InvalidSamplePosition);
        }
        self.contributions
            .iter()
            .try_fold(self.baseline_acceleration, |total, contribution| {
                let displacement = contribution.position.subtract(position);
                let distance_squared = displacement.squared_length();
                if !distance_squared.is_finite() {
                    return Err(GravityError::NumericalOverflow);
                }
                let distance = distance_squared.sqrt();
                let mass = contribution
                    .total_mass()
                    .ok_or(GravityError::InvalidMassContribution)?;
                let enclosed_mass = if distance < contribution.radius {
                    mass * (distance / contribution.radius).powi(3)
                } else {
                    mass
                };
                let softened_distance_squared =
                    self.softening.map_or(distance_squared, |softening| {
                        distance_squared + softening * softening
                    });
                if !enclosed_mass.is_finite() || !softened_distance_squared.is_finite() {
                    return Err(GravityError::NumericalOverflow);
                }
                let scale = if distance_squared == 0.0 {
                    0.0
                } else {
                    self.gravitational_constant * enclosed_mass
                        / softened_distance_squared.powf(1.5)
                };
                let next = total.add(displacement.scale(scale));
                if scale.is_finite() && next.is_finite() {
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
