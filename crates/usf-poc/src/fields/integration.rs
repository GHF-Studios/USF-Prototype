use crate::usf_content::{
    fields::mass::{MassContribution, MassField, MassFieldError},
    phenomena::point_mass::PointMass,
    relations::mass_field_sources::MassFieldSources,
};
use usf_core::field::{FieldId, FieldInstance};

fn contributing_masses<'a>(
    masses: &'a [PointMass],
    sources: &'a MassFieldSources,
) -> impl Iterator<Item = &'a PointMass> + 'a {
    masses.iter().filter(|mass| sources.contains(mass.id()))
}

fn mass_contribution(mass: &PointMass) -> MassContribution {
    MassContribution {
        source_phenomenon_id: mass.id(),
        position: mass.state().position,
        radius: mass.state().radius,
        average_density: mass.state().average_density,
    }
}

/// Project the Mass Field source relation onto live PointMass Phenomena.
/// Non-members remain valid evolution targets; this only chooses Field sources.
pub fn mass_field_sources(masses: &[PointMass], sources: &MassFieldSources) -> Vec<PointMass> {
    contributing_masses(masses, sources).cloned().collect()
}

/// Project selected PointMass Phenomena into the mass Field input.
pub fn mass_field_contributions(
    masses: &[PointMass],
    sources: &MassFieldSources,
) -> Vec<MassContribution> {
    contributing_masses(masses, sources)
        .map(mass_contribution)
        .collect()
}

/// Build the authored mass Field from the selected PointMass contributions.
pub fn mass_field_from_point_masses(
    sources: &[PointMass],
) -> Result<FieldInstance<MassField>, MassFieldError> {
    mass_field_from_contributions(sources.iter().map(mass_contribution))
}

/// Build one Mass Field from values projected by POC Phenomenon integration.
/// The Kernel's field evaluator consumes this typed Field and its source
/// contract, not the producer's Phenomenon representation.
pub fn mass_field_from_contributions(
    contributions: impl IntoIterator<Item = MassContribution>,
) -> Result<FieldInstance<MassField>, MassFieldError> {
    let contributions = contributions.into_iter().collect();
    MassField::new(contributions)
        .map(|field| FieldInstance::new(FieldId::new(MassField::DEFINITION_ID), field))
}
