use bevy_ecs::prelude::Resource;
use usf_poc::{
    fields::mass_contributors::MassFieldContributors,
    gravity_field_integration::{
        gravity_field_from_mass_field, mass_field_contributions, mass_field_from_sources,
        mass_field_sources,
    },
    orbital::{
        initial_orbital_semantic_state, OrbitalClassifierDefinition, OrbitalCoordinator,
        PreparedOrbitalStep, ORBITAL_STATE_INSTANCE_ID,
    },
    phenomena::{PointMassPhenomenon, PointMassState},
    transition_error::OrbitalTransitionError,
};

use super::{
    composition::Context, gravity_poc_phenomenon_integration::point_mass_candidate_states,
    POINT_MASS_SCALE,
};

#[derive(Clone, Resource)]
pub(crate) struct GravityTransitionState {
    pub(crate) coordinator: OrbitalCoordinator,
    pub(crate) step_error: Option<OrbitalTransitionError>,
    pub(crate) mass_contributors: MassFieldContributors,
    pub(crate) pending_step: Option<PreparedOrbitalStep>,
}

impl GravityTransitionState {
    fn new(
        mass_contributors: MassFieldContributors,
        classifier_definition: OrbitalClassifierDefinition,
    ) -> Self {
        Self {
            coordinator: OrbitalCoordinator::new(classifier_definition),
            step_error: None,
            mass_contributors,
            pending_step: None,
        }
    }
}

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
        .insert_resource(GravityTransitionState::new(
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
    let masses = initial_masses.iter().cloned().collect::<Vec<_>>();
    let contributions = mass_field_contributions(&masses, contributors);
    let mass_field = mass_field_from_sources(contributions.iter().copied())
        .expect("GravityDefinition validates its initial Mass Field before installation");
    let gravity_field = gravity_field_from_mass_field(
        &mass_field,
        context.settings.gravitational_constant,
        Some(context.settings.softening),
    )
    .expect("GravityDefinition validates its initial Gravity Field before installation");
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
    let settings = context.settings;
    context
        .definition
        .add_phenomenon_system_with_resource_and_semantic_state::<
            PointMassState,
            GravityTransitionState,
            usf_poc::orbital::OrbitalSemanticState,
            usf_poc::orbital::OrbitalSemanticSubject,
        >(
            POINT_MASS_SCALE,
            usf_core::semantic_state::SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
            POINT_MASS_SCALE,
            move |masses, transition, semantic_state| {
                let snapshots = masses.to_vec();
                let sources = mass_field_sources(&snapshots, &transition.mass_contributors);
                let source_field =
                    usf_core::field::FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID);
                match transition.coordinator.prepare_step(
                    semantic_state,
                    &snapshots,
                    &source_field,
                    &sources,
                    settings,
                ) {
                    Ok(prepared) => {
                        match point_mass_candidate_states(masses, prepared.masses.clone()) {
                            Ok(_) => {}
                            Err(error) => {
                                transition.step_error = Some(error);
                                transition.pending_step = None;
                                return;
                            }
                        }
                        transition.pending_step = Some(prepared);
                    }
                    Err(error) => {
                        transition.step_error = Some(error);
                        transition.pending_step = None;
                    }
                }
            },
        );
}
