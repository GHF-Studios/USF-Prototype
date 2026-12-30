use crate::{
    math::Vec3,
    orbit::model_selection::ActiveModel,
    usf_content::{
        fields::{
            gravity::GravitationalField,
            mass::{MassContribution, MassField},
        },
        gravity::PocGravityKernels,
        gravity_model::{GravityError, GravitySettings},
        kernels::{
            gravity::GravityFieldInputs,
            scale_gravity::{ScaleGravityEnvironment, ScaleGravityInputs},
        },
        relations::gravity_scale::PocGravityScaleRelation,
        scales::ScaleSpacetime,
    },
};
use usf_core::{field::FieldInstance, kernel::Kernel};

/// POC execution context for translating parent Mass procedures into a detail-scale frame.
#[derive(Clone, Copy)]
pub(crate) struct RelatedScaleGravityInput<'a> {
    pub relation: &'a PocGravityScaleRelation,
    pub parent_procedures: &'a [MassContribution],
    pub parent_mapping: ScaleSpacetime,
    pub detail_mapping: ScaleSpacetime,
    pub canonical_epoch: f64,
}

/// Evaluate the composed detail-scale relation Kernel from POC runtime state.
pub(crate) fn prepare_related_scale_environment(
    kernels: PocGravityKernels,
    input: RelatedScaleGravityInput<'_>,
    detail_procedures: &[MassContribution],
    settings: GravitySettings,
    authored_baseline: Vec3,
) -> Result<ScaleGravityEnvironment, GravityError> {
    kernels
        .relate_scale
        .expect("POC validation requires the detail scale's relation Kernel")
        .evaluate(&ScaleGravityInputs {
            relation: input.relation,
            parent_contributions: input.parent_procedures,
            detail_contributions: detail_procedures,
            parent_mapping: input.parent_mapping,
            detail_mapping: input.detail_mapping,
            canonical_epoch: input.canonical_epoch,
            settings,
            authored_baseline,
        })
}

/// Compose the Mass and Gravity Field candidates for one authored scale.
/// Installation, definition validation, and transition preparation share this path.
pub(crate) fn prepare_scale_fields(
    kernels: PocGravityKernels,
    procedures: &[MassContribution],
    related_scale: Option<RelatedScaleGravityInput<'_>>,
    mass_baseline_density: f64,
    gravity_baseline_acceleration: Vec3,
    settings: GravitySettings,
    softening: Option<f64>,
) -> Result<(FieldInstance<MassField>, FieldInstance<GravitationalField>), GravityError> {
    let environment = related_scale
        .map(|input| {
            prepare_related_scale_environment(
                kernels,
                input,
                procedures,
                settings,
                gravity_baseline_acceleration,
            )
        })
        .transpose()?;
    let mass = MassField::instance(mass_baseline_density, procedures.to_vec())?;
    let mut derive_field = kernels.derive_field;
    let gravity = derive_field.evaluate(&GravityFieldInputs {
        mass: &mass,
        baseline_acceleration: environment
            .as_ref()
            .map_or(gravity_baseline_acceleration, |value| {
                value.baseline_acceleration
            }),
        gravitational_constant: settings.gravitational_constant,
        softening,
        related_scale_mass: environment
            .as_ref()
            .map_or(&[][..], |value| value.procedures.as_slice()),
    })?;
    Ok((mass, gravity))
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
