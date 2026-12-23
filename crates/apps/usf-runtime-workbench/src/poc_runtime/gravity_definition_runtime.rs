use usf_poc::{
    fields::mass_contributors::MassFieldContributors,
    gravity_runtime::GravityRuntime,
    orbital::{initial_orbital_semantic_state, OrbitalSemanticState},
    phenomena::{PointMassPhenomenon, PointMassState},
};

use super::{gravity_poc_field_integration::prepare_field_instances, POINT_MASS_SCALE};
use crate::composition::Context;

/// A Rust value dependency keeps initialization before evolution registration.
pub(crate) struct PointMassesInstalled;

pub(crate) fn initialize_point_masses(
    context: &mut Context<'_, '_>,
    initial_masses: Vec<PointMassPhenomenon>,
) -> PointMassesInstalled {
    let mass_contributors = take_mass_contributors(context);
    let classifier_definition = context.orbital_classifier;
    install_fields(context, &initial_masses, &mass_contributors);
    context
        .definition
        .install_semantic_state(POINT_MASS_SCALE, initial_orbital_semantic_state());
    context
        .definition
        .install_phenomena(POINT_MASS_SCALE, initial_masses);
    context
        .definition
        .insert_resource(GravityRuntime::from_parts(
            context.settings,
            mass_contributors,
            classifier_definition,
        ));
    PointMassesInstalled
}

fn install_fields(
    context: &mut Context<'_, '_>,
    initial_masses: &[PointMassPhenomenon],
    contributors: &MassFieldContributors,
) {
    let prepared = prepare_field_instances(
        initial_masses,
        contributors,
        context.settings,
        usf_poc::orbital::ActiveModel::SoftenedNBody,
    )
    .expect("GravityDefinition validates its initial Fields before installation");
    let (mass_field, gravity_field) = prepared.into_fields();
    context
        .definition
        .install_field(POINT_MASS_SCALE, mass_field);
    context
        .definition
        .install_field(POINT_MASS_SCALE, gravity_field);
}

pub(crate) fn take_initial_masses(context: &mut Context<'_, '_>) -> Vec<PointMassPhenomenon> {
    std::mem::take(&mut context.initial_masses)
}

pub(crate) fn take_mass_contributors(context: &mut Context<'_, '_>) -> MassFieldContributors {
    std::mem::take(&mut context.mass_contributors)
}

pub(crate) fn advance_point_masses(
    context: &mut Context<'_, '_>,
    _installed: PointMassesInstalled,
) {
    context
        .definition
        .add_phenomenon_system_with_resource_and_semantic_state::<
            PointMassState,
            GravityRuntime,
            OrbitalSemanticState,
            usf_poc::orbital::OrbitalSemanticSubject,
        >(
            POINT_MASS_SCALE,
            GravityRuntime::initial_semantic_state_id(),
            POINT_MASS_SCALE,
            |masses, runtime, semantic_state| runtime.step(masses, semantic_state),
        );
}
