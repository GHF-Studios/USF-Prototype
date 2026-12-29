use crate::{
    math::Vec3,
    usf_content::fields::spherical_mass_procedures::{SphericalMassIndex, SphericalMassSource},
    usf_content::{kernels::gravity::GravityError, universes::poc::PocScale},
};
use usf_core::definition::{FieldDefinition, FieldDefinitionKind};
use usf_core::field::Field;

/// A complete authored procedure in the POC Gravity Field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GravityFieldProcedure {
    BaselineAcceleration(Vec3),
    SphericalMass(crate::usf_content::fields::mass::MassContribution),
    /// A mass procedure imported from a related, coarser scale and expressed
    /// in this Field's local coordinate frame.
    RelatedScaleMass {
        source_scale: PocScale,
        contribution: crate::usf_content::fields::mass::MassContribution,
    },
}

impl SphericalMassSource for GravityFieldProcedure {
    fn spherical_mass(&self) -> Option<crate::usf_content::fields::mass::MassContribution> {
        match self {
            Self::BaselineAcceleration(_) => None,
            Self::SphericalMass(contribution) | Self::RelatedScaleMass { contribution, .. } => {
                Some(*contribution)
            }
        }
    }
}

/// Computed vector Field built from the Mass Field's identified spherical
/// procedures. No sampled grid is required.
#[derive(Clone)]
pub struct GravitationalField {
    pub(crate) procedures: Vec<GravityFieldProcedure>,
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
        self.procedures
            .iter()
            .find_map(|procedure| match procedure {
                GravityFieldProcedure::BaselineAcceleration(value) => Some(*value),
                GravityFieldProcedure::SphericalMass(_)
                | GravityFieldProcedure::RelatedScaleMass { .. } => None,
            })
            .expect("GravitationalField always contains its root baseline procedure")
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
                &self.procedures,
                position,
                self.gravitational_constant,
                self.softening,
                self.opening_angle,
                self.baseline_acceleration(),
            )
            .map_err(|_| GravityError::NumericalOverflow)
    }
}
impl Field for GravitationalField {
    type Address = Vec3;
    type Value = Vec3;
    type Error = GravityError;
    type Procedure = GravityFieldProcedure;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        self.sample(*address).map(Some)
    }

    fn procedures(&self) -> impl Iterator<Item = &Self::Procedure> {
        self.procedures.iter()
    }
}
