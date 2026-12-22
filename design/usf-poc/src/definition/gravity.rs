use bevy_ecs::prelude::Resource;

use crate::{
    composition::Context, definition::POINT_MASS_SCALE, orbital::OrbitalCoordinator,
    phenomena::PointMass, transition_error::OrbitalTransitionError,
};

#[derive(Clone, Resource)]
pub(crate) struct GravityTransitionState {
    pub(crate) coordinator: OrbitalCoordinator,
    pub(crate) step_error: Option<OrbitalTransitionError>,
}

impl Default for GravityTransitionState {
    fn default() -> Self {
        Self {
            coordinator: OrbitalCoordinator::new(),
            step_error: None,
        }
    }
}

/// A Rust value dependency keeps initialization before evolution registration.
pub(crate) struct PointMassesInstalled;

pub(crate) fn initialize_point_masses(
    context: &mut Context<'_, '_>,
    initial_masses: Vec<PointMass>,
) -> PointMassesInstalled {
    context
        .definition
        .install_phenomena(POINT_MASS_SCALE, initial_masses);
    context
        .definition
        .insert_resource(GravityTransitionState::default());
    PointMassesInstalled
}

pub(crate) fn take_initial_masses(context: &mut Context<'_, '_>) -> Vec<PointMass> {
    std::mem::take(&mut context.initial_masses)
}

// The checked-in POC graph selects `scene`; this adapter is an alternate authored graph variant.
#[allow(dead_code)]
pub(crate) fn use_provided_masses(
    _context: &mut Context<'_, '_>,
    masses: Vec<PointMass>,
) -> (Vec<PointMass>, usize) {
    let count = masses.len();
    (masses, count)
}

pub(crate) fn advance_point_masses(
    context: &mut Context<'_, '_>,
    _installed: PointMassesInstalled,
) {
    let settings = context.settings;
    context
        .definition
        .add_phenomenon_system_with_resource::<PointMass, GravityTransitionState>(
            move |masses, transition| match transition.coordinator.prepare_step(masses, settings) {
                Ok(prepared) => {
                    masses.copy_from_slice(&prepared.masses);
                    transition.coordinator = prepared.coordinator;
                }
                Err(error) => {
                    transition.step_error = Some(error);
                }
            },
        );
}
