use usf_core::field::FieldInstance;

pub(crate) use crate::usf_content::gravity::RelatedScaleGravityInput;
use crate::{
    math::Vec3,
    orbit::model_selection::ActiveModel,
    usf_content::{
        fields::mass::MassContribution,
        fields::{gravity::GravitationalField, mass::MassField},
        gravity::{
            PocGravityKernels, prepare_related_scale_environment as prepare_content_environment,
            prepare_scale_fields,
        },
        gravity_model::{GravityError, GravitySettings},
        kernels::scale_gravity::ScaleGravityEnvironment,
    },
};

pub(crate) fn prepare_related_scale_environment(
    kernels: PocGravityKernels,
    input: RelatedScaleGravityInput<'_>,
    detail_procedures: &[MassContribution],
    settings: GravitySettings,
    authored_baseline: Vec3,
) -> Result<ScaleGravityEnvironment, GravityError> {
    prepare_content_environment(
        kernels,
        input,
        detail_procedures,
        settings,
        authored_baseline,
    )
}

pub(crate) fn prepare_scale_field_instances(
    kernels: PocGravityKernels,
    procedures: &[MassContribution],
    related_scale: Option<RelatedScaleGravityInput<'_>>,
    mass_baseline_density: f64,
    gravity_baseline_acceleration: Vec3,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, GravityError> {
    let softening = match active_model {
        ActiveModel::KeplerTwoBody => None,
        ActiveModel::SoftenedNBody => Some(settings.softening),
    };
    prepare_scale_fields(
        kernels,
        procedures,
        related_scale,
        mass_baseline_density,
        gravity_baseline_acceleration,
        settings,
        softening,
    )
    .map(|(mass, gravity)| PreparedFieldInstances(mass, gravity))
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
