use std::sync::{Arc, Mutex};

use crate::{
    composition::Context, definition::POINT_MASS_SCALE, orbital::OrbitalCoordinator,
    phenomena::PointMass,
};
/// A Rust value dependency keeps initialization before evolution registration.
pub(crate) struct PointMassesInstalled;

pub(crate) fn initialize_point_masses(
    context: &mut Context<'_, '_>,
    initial_masses: Vec<PointMass>,
) -> PointMassesInstalled {
    context
        .definition
        .install_phenomena(POINT_MASS_SCALE, initial_masses);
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
    let step_error = context.step_error.clone();
    let orbital_coordinator: Arc<Mutex<OrbitalCoordinator>> = context.orbital_coordinator.clone();
    context
        .definition
        .add_phenomenon_system::<PointMass>(move |masses| match orbital_coordinator.lock() {
            Ok(mut coordinator) => match coordinator.prepare_step(masses, settings) {
                Ok(prepared) => {
                    *masses = prepared.masses;
                    *coordinator = prepared.coordinator;
                }
                Err(error) => {
                    if let Ok(mut status) = step_error.lock() {
                        *status = Some(error);
                    }
                }
            },
            Err(_) => {
                if let Ok(mut status) = step_error.lock() {
                    *status = Some("orbital semantic state lock poisoned".into());
                }
            }
        });
}
