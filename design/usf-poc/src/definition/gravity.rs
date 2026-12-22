use bevy_ecs::prelude::Resource;

use crate::{
    composition::Context,
    definition::POINT_MASS_SCALE,
    fields::relations::FieldPhenomenonRelations,
    gravity_poc_phenomenon_integration::point_mass_snapshot,
    orbital::OrbitalCoordinator,
    phenomena::{PointMassPhenomenon, PointMassState},
    transition_error::OrbitalTransitionError,
};

#[derive(Clone, Resource)]
pub(crate) struct GravityTransitionState {
    pub(crate) coordinator: OrbitalCoordinator,
    pub(crate) step_error: Option<OrbitalTransitionError>,
    pub(crate) field_relations: FieldPhenomenonRelations,
}

impl GravityTransitionState {
    fn new(field_relations: FieldPhenomenonRelations) -> Self {
        Self {
            coordinator: OrbitalCoordinator::new(),
            step_error: None,
            field_relations,
        }
    }
}

/// A Rust value dependency keeps initialization before evolution registration.
pub(crate) struct PointMassesInstalled;

pub(crate) fn initialize_point_masses(
    context: &mut Context<'_, '_>,
    initial_masses: Vec<PointMassPhenomenon>,
) -> PointMassesInstalled {
    let field_relations = take_field_relations(context);
    context
        .definition
        .install_phenomena(POINT_MASS_SCALE, initial_masses);
    context
        .definition
        .insert_resource(GravityTransitionState::new(field_relations));
    PointMassesInstalled
}

pub(crate) fn take_initial_masses(context: &mut Context<'_, '_>) -> Vec<PointMassPhenomenon> {
    std::mem::take(&mut context.initial_masses)
}

pub(crate) fn take_field_relations(context: &mut Context<'_, '_>) -> FieldPhenomenonRelations {
    std::mem::take(&mut context.field_relations)
}

// The checked-in POC graph selects `scene`; this adapter is an alternate authored graph variant.
#[allow(dead_code)]
pub(crate) fn use_provided_masses(
    _context: &mut Context<'_, '_>,
    masses: Vec<PointMassPhenomenon>,
) -> (Vec<PointMassPhenomenon>, usize) {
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
        .add_phenomenon_system_with_resource::<PointMassState, GravityTransitionState>(
            move |masses, transition| {
                let snapshots = masses.iter().map(point_mass_snapshot).collect::<Vec<_>>();
                let contributors = transition
                    .field_relations
                    .contributors(&usf::field::FieldId::new(crate::definition::MASS_ID));
                let sources = snapshots
                    .iter()
                    .filter(|body| contributors.is_some_and(|ids| ids.contains(&body.phenomenon)))
                    .copied()
                    .collect::<Vec<_>>();
                match transition
                    .coordinator
                    .prepare_step(&snapshots, &sources, settings)
                {
                    Ok(prepared) => {
                        let mut next = prepared
                            .masses
                            .into_iter()
                            .map(|body| (body.phenomenon, body))
                            .collect::<std::collections::BTreeMap<_, _>>();
                        for phenomenon in masses {
                            let body = next
                                .remove(&phenomenon.id())
                                .expect("the gravity step preserves Phenomenon identity");
                            *phenomenon.state_mut() = PointMassState {
                                mass: body.mass,
                                position: body.position,
                                velocity: body.velocity,
                            };
                        }
                        transition.coordinator = prepared.coordinator;
                    }
                    Err(error) => {
                        transition.step_error = Some(error);
                    }
                }
            },
        );
}
