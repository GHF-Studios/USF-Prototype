use usf_core::{field::FieldInstance, kernel::Kernel};

use crate::{
    fields::integration::{mass_field_contributions, mass_field_from_contributions},
    orbit::model_selection::ActiveModel,
    usf_content::{
        fields::{gravity::GravitationalField, mass::MassField},
        kernels::gravity::{self, GravityError, GravityFieldInputs, GravitySettings},
        phenomena::point_mass::PointMassBody,
        relations::mass_field_sources::MassFieldSources,
    },
};

pub(crate) fn prepare_field_instances(
    masses: &[PointMassBody],
    sources: &MassFieldSources,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, GravityError> {
    let contributions = mass_field_contributions(masses, sources);
    let mass = mass_field_from_contributions(contributions.iter().copied())?;
    let softening = match active_model {
        ActiveModel::KeplerTwoBody => None,
        ActiveModel::SoftenedNBody => Some(settings.softening),
    };
    let gravity = gravity::GravityKernel.evaluate(&GravityFieldInputs {
        mass: &mass,
        gravitational_constant: settings.gravitational_constant,
        softening,
    })?;
    Ok(PreparedFieldInstances(mass, gravity))
}

pub(crate) struct PreparedFieldInstances(
    FieldInstance<MassField>,
    FieldInstance<GravitationalField>,
);

impl PreparedFieldInstances {
    pub(crate) fn into_fields(
        self,
    ) -> (FieldInstance<MassField>, FieldInstance<GravitationalField>) {
        (self.0, self.1)
    }
}
