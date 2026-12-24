use crate::{
    gravity::{GravityError, Vec3},
    mass_classifier,
};
use usf_core::{
    definition::{FieldDefinition, FieldDefinitionKind},
    field::FieldRead,
};

/// A mass Field that can identify the source locations relevant to its
/// samples. The gravity Kernel consumes this contract, not PointMass state or
/// the Field's storage representation.
pub trait MassSourceField: FieldRead<Address = Vec3, Value = f64, Error = GravityError> {
    /// The procedural source descriptions consumed by the gravity Kernel.
    /// Sampling this Field returns density; the Kernel copies these source
    /// definitions rather than trying to reconstruct them from samples.
    fn mass_sources(&self) -> &[MassSource];
}

/// A POC mass contribution projected from whatever content supplies the Field.
/// Identity, velocity, and other Phenomenon state do not belong to this input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassSource {
    pub position: Vec3,
    pub radius: f64,
    pub average_density: f64,
}

impl MassSource {
    pub fn total_mass(self) -> f64 {
        mass_classifier::classify_sphere(self.radius, self.average_density)
            .map_or(f64::NAN, |classification| classification.total_mass)
    }
}

/// Analytical scalar density Field composed from uniform spherical sources.
/// Overlapping spheres add density; there is no stored grid.
pub struct MassField {
    sources: Vec<MassSource>,
}
impl MassField {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "mass";

    pub fn new(sources: Vec<MassSource>) -> Result<Self, GravityError> {
        if sources.iter().any(|source| {
            !source.position.is_finite()
                || !source.radius.is_finite()
                || source.radius <= 0.0
                || !source.radius.powi(2).is_finite()
                || !source.average_density.is_finite()
                || source.average_density < 0.0
                || !source.total_mass().is_finite()
        }) {
            return Err(GravityError::InvalidMassSource);
        }
        Ok(Self { sources })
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

impl MassSourceField for MassField {
    fn mass_sources(&self) -> &[MassSource] {
        &self.sources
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
        let mut density = 0.0;
        for source in &self.sources {
            let distance_squared = source.position.subtract(*position).squared_length();
            if !distance_squared.is_finite() {
                return Err(GravityError::NumericalOverflow);
            }
            if distance_squared <= source.radius.powi(2) {
                density += source.average_density;
                if !density.is_finite() {
                    return Err(GravityError::NumericalOverflow);
                }
            }
        }
        Ok(Some(if density == 0.0 { 0.0 } else { density }))
    }
}
