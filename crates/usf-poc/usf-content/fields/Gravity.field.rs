use crate::{
    fields::spatial_index::SphericalMassIndex, math::Vec3,
    usf_content::kernels::gravity::GravityError,
};
use usf_core::definition::{FieldDefinition, FieldDefinitionKind};
use usf_core::field::{Field, FieldRead};

/// Computed vector Field built from the Mass Field's identified spherical
/// procedures. No sampled grid is required.
#[derive(Clone)]
pub struct GravitationalField {
    /// Durable root contribution for a universe with no mass procedures.
    pub(crate) baseline_acceleration: Vec3,
    /// Mass Field procedures retained as the basis from which this
    /// gravitational Field is derived.
    pub(crate) mass_procedures: Vec<crate::usf_content::fields::mass::MassContribution>,
    pub(crate) spatial_index: SphericalMassIndex,
    pub(crate) gravitational_constant: f64,
    pub(crate) softening: Option<f64>,
    pub(crate) opening_angle: f64,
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
            description: "Continuous acceleration Field with a zero-acceleration root baseline, derived from uniform spherical mass procedures through a spatial tree; nearby interactions are exact and distant cells use a Barnes–Hut monopole approximation.".into(),
            kind: FieldDefinitionKind::Computed,
            source_field_ids: Self::SOURCE_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
        }
    }

    pub fn sample(&self, position: Vec3) -> Result<Vec3, GravityError> {
        if !position.is_finite() {
            return Err(GravityError::InvalidSamplePosition);
        }
        self.spatial_index
            .acceleration_at(
                &self.mass_procedures,
                position,
                self.gravitational_constant,
                self.softening,
                self.opening_angle,
                self.baseline_acceleration,
            )
            .map_err(|_| GravityError::NumericalOverflow)
    }
}
impl Field for GravitationalField {
    type Procedure = crate::usf_content::fields::mass::MassContribution;

    fn procedures(&self) -> impl Iterator<Item = &Self::Procedure> {
        self.mass_procedures.iter()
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
