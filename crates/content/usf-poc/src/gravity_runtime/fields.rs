use usf_core::field::FieldInstance;

use crate::{
    fields::{
        gravity::GravitationalField, mass::MassField, mass_contributors::MassFieldContributors,
    },
    gravity::{GravityError, GravitySettings},
    gravity_field_integration::{
        gravity_field_from_mass_field, mass_field_contributions, mass_field_from_sources,
    },
    orbital::ActiveModel,
    phenomena::PointMassPhenomenon,
};

pub fn prepare_field_instances(
    masses: &[PointMassPhenomenon],
    contributors: &MassFieldContributors,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, GravityError> {
    let contributions = mass_field_contributions(masses, contributors);
    let mass = mass_field_from_sources(contributions.iter().copied())?;
    let softening = match active_model {
        ActiveModel::KeplerTwoBody => None,
        ActiveModel::SoftenedNBody => Some(settings.softening),
    };
    let gravity = gravity_field_from_mass_field(&mass, settings.gravitational_constant, softening)?;
    Ok(PreparedFieldInstances(mass, gravity))
}

pub struct PreparedFieldInstances(FieldInstance<MassField>, FieldInstance<GravitationalField>);

impl PreparedFieldInstances {
    pub fn into_fields(self) -> (FieldInstance<MassField>, FieldInstance<GravitationalField>) {
        (self.0, self.1)
    }
}
