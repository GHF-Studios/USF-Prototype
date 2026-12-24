use crate::{
    fields::mass::{MassField, MassSource},
    fields::mass_contributors::MassFieldContributors,
    gravity::{GravitationalField, GravityError, GravitySettings, PointMass, Vec3},
    kernels::gravity::{GravityFieldInputs, GravityKernel},
};
use usf_core::{
    field::{FieldId, FieldInstance, FieldRead},
    kernel::Kernel,
};

fn contributing_masses<'a>(
    masses: &'a [PointMass],
    contributors: &'a MassFieldContributors,
) -> impl Iterator<Item = &'a PointMass> + 'a {
    masses
        .iter()
        .filter(|mass| contributors.contains(mass.id()))
}

/// Project the mass Field's contributor set onto live PointMass Phenomena.
/// Non-members remain valid evolution targets; this only chooses Field sources.
pub fn mass_field_sources(
    masses: &[PointMass],
    contributors: &MassFieldContributors,
) -> Vec<PointMass> {
    contributing_masses(masses, contributors).cloned().collect()
}

/// Project selected PointMass Phenomena into the mass Field input.
pub fn mass_field_contributions(
    masses: &[PointMass],
    contributors: &MassFieldContributors,
) -> Vec<MassSource> {
    contributing_masses(masses, contributors)
        .map(|mass| MassSource {
            position: mass.state().position,
            radius: mass.state().radius,
            average_density: mass.state().average_density,
        })
        .collect()
}

/// Build the authored mass Field from the selected PointMass contributions.
pub fn mass_field_from_point_masses(
    sources: &[PointMass],
) -> Result<FieldInstance<MassField>, GravityError> {
    mass_field_from_sources(sources.iter().map(|source| MassSource {
        position: source.state().position,
        radius: source.state().radius,
        average_density: source.state().average_density,
    }))
}

/// Build one mass Field from projected values supplied by any POC Phenomenon
/// integration. The Kernel consumes this Field and does not know those types.
pub fn mass_field_from_sources(
    contributions: impl IntoIterator<Item = MassSource>,
) -> Result<FieldInstance<MassField>, GravityError> {
    let contributions = contributions.into_iter().collect();
    MassField::new(contributions)
        .map(|field| FieldInstance::new(FieldId::new(MassField::DEFINITION_ID), field))
}

/// Evaluate the gravity Kernel from the Mass Field instance used by the POC.
/// `None` selects the exact inverse-square model used for isolated pairs.
pub fn gravity_field_from_mass_field(
    mass_field: &FieldInstance<MassField>,
    gravitational_constant: f64,
    softening: Option<f64>,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    GravityKernel.evaluate(&GravityFieldInputs {
        mass: mass_field,
        gravitational_constant,
        softening,
    })
}

/// POC integration from PointMass Phenomena into the mass and gravity Fields.
/// Evaluate the gravity Kernel over the selected PointMass mass Field.
pub fn point_mass_gravity_field(
    sources: &[PointMass],
    settings: GravitySettings,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass_field = mass_field_from_point_masses(sources)?;
    gravity_field_from_mass_field(
        &mass_field,
        settings.gravitational_constant,
        Some(settings.softening),
    )
}

/// Sample the exact pair model through the same typed Field/Kernel path.
pub fn sample_unsoftened_field(
    sources: &[PointMass],
    gravitational_constant: f64,
    position: Vec3,
) -> Result<Vec3, GravityError> {
    unsoftened_point_mass_gravity_field(sources, gravitational_constant)?
        .sample(&position)
        .and_then(|sample| sample.ok_or(GravityError::MissingMassSample))
}

/// Evaluate the exact two-body gravity representation from its authored mass
/// Field. The resulting Field can be retained or sampled independently.
pub fn unsoftened_point_mass_gravity_field(
    sources: &[PointMass],
    gravitational_constant: f64,
) -> Result<FieldInstance<GravitationalField>, GravityError> {
    let mass = mass_field_from_point_masses(sources)?;
    gravity_field_from_mass_field(&mass, gravitational_constant, None)
}
