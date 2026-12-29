use usf_core::{field::FieldInstance, kernel::Kernel};

use crate::{
    math::Vec3,
    orbit::model_selection::ActiveModel,
    poc_mass_field_bridge::mass_field_from_procedures,
    usf_content::{
        fields::mass::MassContribution,
        fields::{gravity::GravitationalField, mass::MassField},
        gravity_model::{GravityError, GravitySettings},
        kernels::{
            gravity::GravityFieldInputs,
            scale_gravity::{ScaleGravityEnvironment, ScaleGravityInputs},
        },
        relations::gravity_scale::PocGravityScaleRelation,
        universes::poc::{PocGravityKernels, ScaleSpacetime},
    },
};

#[derive(Clone, Copy)]
pub(crate) struct RelatedScaleGravityInput<'a> {
    pub relation: &'a PocGravityScaleRelation,
    pub parent_procedures: &'a [MassContribution],
    pub parent_mapping: ScaleSpacetime,
    pub detail_mapping: ScaleSpacetime,
    pub canonical_epoch: f64,
}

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

pub(crate) fn prepare_scale_field_instances(
    kernels: PocGravityKernels,
    procedures: &[MassContribution],
    related_scale: Option<RelatedScaleGravityInput<'_>>,
    mass_baseline_density: f64,
    gravity_baseline_acceleration: Vec3,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, GravityError> {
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
    prepare_field_instances(
        procedures,
        environment
            .as_ref()
            .map_or(&[][..], |value| value.procedures.as_slice()),
        mass_baseline_density,
        environment
            .as_ref()
            .map_or(gravity_baseline_acceleration, |value| {
                value.baseline_acceleration
            }),
        settings,
        active_model,
        kernels,
    )
}

fn prepare_field_instances(
    procedures: &[MassContribution],
    related_scale_mass: &[(
        crate::usf_content::universes::poc::PocScale,
        MassContribution,
    )],
    mass_baseline_density: f64,
    gravity_baseline_acceleration: Vec3,
    settings: GravitySettings,
    active_model: ActiveModel,
    mut kernels: PocGravityKernels,
) -> Result<PreparedFieldInstances, GravityError> {
    let mass = mass_field_from_procedures(procedures.iter().copied(), mass_baseline_density)?;
    let softening = match active_model {
        ActiveModel::KeplerTwoBody => None,
        ActiveModel::SoftenedNBody => Some(settings.softening),
    };
    let gravity = kernels.derive_field.evaluate(&GravityFieldInputs {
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
