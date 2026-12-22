use crate::{
    fields::mass::{MassField, MassSource},
    gravity::{GravitationalField, GravityError, GravitySettings, PointMass, Vec3},
    kernels::gravity::GravityKernel,
};

pub(crate) fn mass_field_from_point_masses(
    sources: &[PointMass],
) -> Result<MassField, GravityError> {
    let contributions = sources
        .iter()
        .map(|source| MassSource {
            position: source.position,
            mass: source.mass,
        })
        .collect();
    MassField::new(contributions)
}

/// POC integration from PointMass Phenomena into the mass and gravity Fields.
pub(crate) fn point_mass_gravity_field(
    sources: &[PointMass],
    settings: GravitySettings,
) -> Result<GravitationalField, GravityError> {
    GravityKernel::evaluate(
        &mass_field_from_point_masses(sources)?,
        sources.iter().map(|source| source.position),
        settings,
    )
}

/// Sample the exact pair model through the same typed Field/Kernel path.
pub(crate) fn sample_unsoftened_field(
    sources: &[PointMass],
    gravitational_constant: f64,
    position: Vec3,
) -> Result<Vec3, GravityError> {
    let mass = mass_field_from_point_masses(sources)?;
    GravityKernel::evaluate_unsoftened(
        &mass,
        sources.iter().map(|source| source.position),
        gravitational_constant,
    )?
    .sample(position)
}
