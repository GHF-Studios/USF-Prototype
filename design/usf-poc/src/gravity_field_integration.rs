use crate::{
    fields::mass::{MassField, MassSource},
    gravity::{GravitationalField, GravityError, GravitySettings, PointMass, Vec3},
    kernels::gravity::GravityKernel,
};
use usf::field::{FieldId, FieldInstance, FieldRead};

pub(crate) fn mass_field_from_point_masses(
    sources: &[PointMass],
) -> Result<FieldInstance<MassField>, GravityError> {
    let contributions = sources
        .iter()
        .map(|source| MassSource {
            position: source.position,
            mass: source.mass,
        })
        .collect();
    MassField::new(contributions)
        .map(|field| FieldInstance::new(FieldId::new(crate::definition::MASS_ID), field))
}

/// POC integration from PointMass Phenomena into the mass and gravity Fields.
pub(crate) fn point_mass_gravity_field(
    sources: &[PointMass],
    settings: GravitySettings,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass_field = mass_field_from_point_masses(sources)?;
    GravityKernel::evaluate(&mass_field, settings)
}

/// Sample the exact pair model through the same typed Field/Kernel path.
pub(crate) fn sample_unsoftened_field(
    sources: &[PointMass],
    gravitational_constant: f64,
    position: Vec3,
) -> Result<Vec3, GravityError> {
    unsoftened_gravity_field_from_point_masses(sources, gravitational_constant)?
        .sample(&position)
        .and_then(|sample| sample.ok_or(GravityError::MissingMassSample))
}

pub(crate) fn unsoftened_gravity_field_from_point_masses(
    sources: &[PointMass],
    gravitational_constant: f64,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass = mass_field_from_point_masses(sources)?;
    GravityKernel::evaluate_unsoftened(&mass, gravitational_constant)
}
