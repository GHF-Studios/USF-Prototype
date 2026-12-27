use crate::{math::Vec3, usf_content::classifiers::mass as mass_classifier};
use usf_core::definition::{FieldDefinition, FieldDefinitionKind};
use usf_core::field::FieldRead;

/// A mass Field that exposes its procedural contributions to compatible
/// Kernels. Sampling yields density; a Kernel can copy these procedures rather
/// than reconstructing them from sampled values.
pub trait MassContributionField:
    FieldRead<Address = Vec3, Value = f64, Error = MassFieldError>
{
    fn contributions(&self) -> &[MassContribution];
}

/// Failures produced by sampling or constructing the analytical Mass Field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MassFieldError {
    InvalidContribution,
    InvalidSamplePosition,
    NumericalOverflow,
}

/// One identified spherical procedure contributing to the POC's mass Field.
/// The stable source Phenomenon identity is provenance; its other state is not
/// copied into this Field contribution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassContribution {
    pub source_phenomenon_id: usf_core::phenomenon::PhenomenonId,
    pub position: Vec3,
    pub radius: f64,
    pub average_density: f64,
}

impl MassContribution {
    pub fn total_mass(self) -> Option<f64> {
        mass_classifier::classify_sphere(self.radius, self.average_density)
            .map(|classification| classification.total_mass)
    }

    pub fn is_valid(self) -> bool {
        self.position.is_finite()
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.radius.powi(2).is_finite()
            && self.average_density.is_finite()
            && self.average_density >= 0.0
            && self.total_mass().is_some()
    }
}

/// Analytical scalar density Field composed from uniform spherical sources.
/// Overlapping spheres add density; there is no stored grid.
#[derive(Clone)]
pub struct MassField {
    contributions: Vec<MassContribution>,
}
impl MassField {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "mass";

    pub fn new(contributions: Vec<MassContribution>) -> Result<Self, MassFieldError> {
        if contributions
            .iter()
            .any(|contribution| !contribution.is_valid())
        {
            return Err(MassFieldError::InvalidContribution);
        }
        Ok(Self { contributions })
    }

    /// Rust-authored description of the mass Field, kept beside its sampling
    /// implementation and procedural source data.
    pub fn definition() -> FieldDefinition {
        FieldDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Mass density".into(),
            rust_type: std::any::type_name::<Self>().into(),
            address_type: std::any::type_name::<Vec3>().into(),
            value_type: std::any::type_name::<f64>().into(),
            description: "Analytical scalar density Field. Uniform spherical sources add where they overlap; no sampled grid is required.".into(),
            kind: FieldDefinitionKind::Computed,
            source_field_ids: Vec::new(),
        }
    }
}

impl MassContributionField for MassField {
    fn contributions(&self) -> &[MassContribution] {
        &self.contributions
    }
}

impl FieldRead for MassField {
    type Address = Vec3;
    type Value = f64;
    type Error = MassFieldError;
    fn sample(&self, position: &Vec3) -> Result<Option<f64>, MassFieldError> {
        if !position.is_finite() {
            return Err(MassFieldError::InvalidSamplePosition);
        }
        let mut density = 0.0;
        for contribution in &self.contributions {
            let distance_squared = contribution.position.subtract(*position).squared_length();
            if !distance_squared.is_finite() {
                return Err(MassFieldError::NumericalOverflow);
            }
            if distance_squared <= contribution.radius.powi(2) {
                density += contribution.average_density;
                if !density.is_finite() {
                    return Err(MassFieldError::NumericalOverflow);
                }
            }
        }
        Ok(Some(if density == 0.0 { 0.0 } else { density }))
    }
}
