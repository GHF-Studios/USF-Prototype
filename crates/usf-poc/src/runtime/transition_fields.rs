use usf_core::{field::FieldInstance, kernel::Kernel};

use crate::{
    fields::integration::mass_field_from_procedures,
    math::Vec3,
    orbit::model_selection::ActiveModel,
    usf_content::{
        fields::mass::MassContribution,
        fields::{gravity::GravitationalField, mass::MassField},
        kernels::gravity::{self, GravityError, GravityFieldInputs, GravitySettings},
    },
};

pub(crate) fn prepare_field_instances(
    procedures: &[MassContribution],
    related_scale_mass: &[(
        crate::usf_content::universes::poc::PocScale,
        MassContribution,
    )],
    mass_baseline_density: f64,
    gravity_baseline_acceleration: Vec3,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, GravityError> {
    let mass = mass_field_from_procedures(procedures.iter().copied(), mass_baseline_density)?;
    let softening = match active_model {
        ActiveModel::KeplerTwoBody => None,
        ActiveModel::SoftenedNBody => Some(settings.softening),
    };
    let gravity = gravity::GravityKernel.evaluate(&GravityFieldInputs {
        mass: &mass,
        baseline_acceleration: gravity_baseline_acceleration,
        gravitational_constant: settings.gravitational_constant,
        softening,
        related_scale_mass,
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
