use bevy_ecs::prelude::Resource;
use usf_poc::{
    fields::relations::FieldPhenomenonRelations,
    gravity_field_integration::{
        mass_field_from_point_masses, mass_field_sources, point_mass_gravity_field,
    },
    orbital::{initial_orbital_semantic_state, OrbitalCoordinator, ORBITAL_STATE_INSTANCE_ID},
    phenomena::{PointMassPhenomenon, PointMassState},
    transition_error::OrbitalTransitionError,
};

use crate::{
    composition::Context,
    gravity_poc_phenomenon_integration::{point_mass_candidate_states, point_mass_snapshot},
    POINT_MASS_SCALE,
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
    install_fields(context, &initial_masses, &field_relations);
    context
        .definition
        .install_semantic_state(POINT_MASS_SCALE, initial_orbital_semantic_state());
    context
        .definition
        .install_phenomena(POINT_MASS_SCALE, initial_masses);
    context
        .definition
        .insert_resource(GravityTransitionState::new(field_relations));
    PointMassesInstalled
}

fn install_fields(
    context: &mut Context<'_, '_>,
    initial_masses: &[PointMassPhenomenon],
    relations: &FieldPhenomenonRelations,
) {
    let masses = initial_masses
        .iter()
        .map(point_mass_snapshot)
        .collect::<Vec<_>>();
    for scale in context.definition.spatial_scales().to_vec() {
        let at_scale = if scale == POINT_MASS_SCALE {
            masses.as_slice()
        } else {
            &[]
        };
        let sources = mass_field_sources(at_scale, relations);
        if let Ok(mass_field) = mass_field_from_point_masses(&sources) {
            context.definition.install_field(scale, mass_field);
        }
        if let Ok(gravity_field) = point_mass_gravity_field(&sources, context.settings) {
            context.definition.install_field(scale, gravity_field);
        }
    }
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
        .add_phenomenon_system_with_resource_and_semantic_state::<
            PointMassState,
            GravityTransitionState,
            usf_poc::orbital::OrbitalSemanticState,
            usf_poc::orbital::OrbitalSemanticSubject,
        >(
            POINT_MASS_SCALE,
            usf::semantic_state::SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
            POINT_MASS_SCALE,
            move |masses, transition, semantic_state| {
                let snapshots = masses.iter().map(point_mass_snapshot).collect::<Vec<_>>();
                let sources = mass_field_sources(&snapshots, &transition.field_relations);
                let source_field =
                    usf::field::FieldId::new(usf_poc::fields::mass::MassField::DEFINITION_ID);
                match transition.coordinator.prepare_step(
                    semantic_state,
                    &snapshots,
                    &source_field,
                    &sources,
                    settings,
                ) {
                    Ok(prepared) => {
                        let updates = match point_mass_candidate_states(masses, prepared.masses) {
                            Ok(updates) => updates,
                            Err(error) => {
                                transition.step_error = Some(error);
                                return;
                            }
                        };
                        for (phenomenon, state) in masses.iter_mut().zip(updates) {
                            *phenomenon.state_mut() = state;
                        }
                        transition.coordinator = prepared.coordinator;
                        *semantic_state = prepared.semantic_state;
                    }
                    Err(error) => {
                        transition.step_error = Some(error);
                    }
                }
            },
        );
}
