use crate::{
    math::Vec3,
    usf_content::fields::spherical_mass_index::{SphericalMassIndex, SphericalMassSource},
    usf_content::semantic_states::spherical_mass::SphericalMass,
};
use usf_core::definition::{FieldDefinition, FieldDefinitionKind};
use usf_core::field::{Field, FieldId, FieldInstance};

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
    /// Stable logical identity shared with the classification and eventual
    /// Phenomenon manifestation. The Field does not contain a Phenomenon.
    pub identity: usf_core::phenomenon::PhenomenonId,
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f64,
    pub average_density: f64,
}

impl MassContribution {
    /// Project spherical-mass semantics into this Field's procedure
    /// representation. This is a POC-authored cross-layer mapping; it does not
    /// make the Field a container for the Phenomenon manifestation.
    pub fn from_spherical_mass(
        identity: usf_core::phenomenon::PhenomenonId,
        state: &SphericalMass,
    ) -> Self {
        Self {
            identity,
            position: state.position,
            velocity: state.velocity,
            radius: state.radius,
            average_density: state.average_density,
        }
    }
}

/// A complete authored procedure in the POC Mass Field.
///
/// The baseline is part of the Field's procedure set just like each spherical
/// source. Only spherical procedures describe classifiable finite masses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MassFieldProcedure {
    BaselineDensity(f64),
    UniformSphere(MassContribution),
}

/// Domain-level access required by the current gravity Kernel. A concrete Mass
/// Field may store these procedures in any representation that can visit the
/// procedures it exposes; the Kernel does not depend on that storage type.
pub trait MassProcedureAccess {
    fn visit_mass_procedures(&self, visit: &mut dyn FnMut(&MassFieldProcedure));
}

impl MassProcedureAccess for Vec<MassFieldProcedure> {
    fn visit_mass_procedures(&self, visit: &mut dyn FnMut(&MassFieldProcedure)) {
        for procedure in self {
            visit(procedure);
        }
    }
}

impl SphericalMassSource for MassFieldProcedure {
    fn spherical_mass(&self) -> Option<MassContribution> {
        match self {
            Self::BaselineDensity(_) => None,
            Self::UniformSphere(contribution) => Some(*contribution),
        }
    }
}

impl MassContribution {
    pub fn total_mass(self) -> Option<f64> {
        let total_mass =
            (4.0 / 3.0) * std::f64::consts::PI * self.radius.powi(3) * self.average_density;
        (self.radius.is_finite()
            && self.radius > 0.0
            && self.average_density.is_finite()
            && self.average_density >= 0.0
            && total_mass.is_finite())
        .then_some(total_mass)
    }

    pub fn is_valid(self) -> bool {
        self.position.is_finite()
            && self.velocity.is_finite()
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
    procedures: Vec<MassFieldProcedure>,
    spatial_index: SphericalMassIndex,
}
impl MassField {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "mass";

    pub fn with_baseline(
        baseline_density: f64,
        contributions: Vec<MassContribution>,
    ) -> Result<Self, MassFieldError> {
        if !baseline_density.is_finite() || baseline_density < 0.0 {
            return Err(MassFieldError::InvalidContribution);
        }
        if contributions
            .iter()
            .any(|contribution| !contribution.is_valid())
        {
            return Err(MassFieldError::InvalidContribution);
        }
        let mut procedures = Vec::with_capacity(contributions.len() + 1);
        procedures.push(MassFieldProcedure::BaselineDensity(baseline_density));
        procedures.extend(
            contributions
                .iter()
                .copied()
                .map(MassFieldProcedure::UniformSphere),
        );
        let spatial_index =
            SphericalMassIndex::new(&procedures).map_err(|_| MassFieldError::NumericalOverflow)?;
        Ok(Self {
            procedures,
            spatial_index,
        })
    }

    /// Build the identified Field instance consumed by POC Kernels and the
    /// runtime host from the authored baseline and procedure set.
    pub fn instance(
        baseline_density: f64,
        contributions: Vec<MassContribution>,
    ) -> Result<FieldInstance<Self>, MassFieldError> {
        Self::with_baseline(baseline_density, contributions)
            .map(|field| FieldInstance::new(FieldId::new(Self::DEFINITION_ID), field))
    }

    pub fn baseline_density(&self) -> f64 {
        self.procedures
            .iter()
            .find_map(|procedure| match procedure {
                MassFieldProcedure::BaselineDensity(value) => Some(*value),
                MassFieldProcedure::UniformSphere(_) => None,
            })
            .expect("MassField always contains its root baseline procedure")
    }

    pub fn contributions(&self) -> impl Iterator<Item = &MassContribution> {
        self.procedures
            .iter()
            .filter_map(|procedure| match procedure {
                MassFieldProcedure::BaselineDensity(_) => None,
                MassFieldProcedure::UniformSphere(contribution) => Some(contribution),
            })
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

impl Field for MassField {
    type Address = Vec3;
    type Value = f64;
    type Error = MassFieldError;
    type Procedures = Vec<MassFieldProcedure>;

    fn sample(&self, position: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        if !position.is_finite() {
            return Err(MassFieldError::InvalidSamplePosition);
        }
        let density = self
            .spatial_index
            .density_at(&self.procedures, *position, self.baseline_density())
            .map_err(|_| MassFieldError::NumericalOverflow)?;
        Ok(Some(if density == 0.0 { 0.0 } else { density }))
    }

    fn procedures(&self) -> &Self::Procedures {
        &self.procedures
    }
}
