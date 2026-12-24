//! Gravity-specific state hosted by the Bevy runtime.

use bevy_ecs::prelude::Resource;

use crate::{
    definition::GravityDefinition,
    fields::mass_contributors::MassFieldContributors,
    gravity::{GravitySettings, PointMass},
    gravity_field_integration::mass_field_sources,
    orbital::{
        ActiveModel, OrbitalClassifierDefinition, OrbitalCoordinator, OrbitalSemanticStateInstance,
        PreparedOrbitalStep, ORBITAL_STATE_INSTANCE_ID,
    },
    transition_error::OrbitalTransitionError,
};
use usf_core::{field::FieldId, semantic_state::SemanticStateId};

#[path = "gravity_runtime/fields.rs"]
mod fields;

pub use fields::{prepare_field_instances, PreparedFieldInstances};

/// Gravity-specific mutable state installed as a resource in the Bevy host.
/// The host owns the `World`, schedules, Phenomena, Semantic State, and Fields.
#[derive(Clone, Resource)]
pub struct GravityRuntime {
    coordinator: OrbitalCoordinator,
    mass_contributors: MassFieldContributors,
    settings: GravitySettings,
    step_error: Option<OrbitalTransitionError>,
    pending_step: Option<PreparedOrbitalStep>,
}

/// A validated gravity transition ready for the host adapter to publish.
#[derive(Clone)]
pub struct PreparedGravityTransition {
    pub masses: Vec<PointMass>,
    pub semantic_state: OrbitalSemanticStateInstance,
    pub coordinator: OrbitalCoordinator,
    pub mass_contributors: MassFieldContributors,
}

impl GravityRuntime {
    pub fn new(definition: &GravityDefinition) -> Self {
        Self::from_parts(
            definition.settings(),
            definition.mass_contributors().clone(),
            definition.orbital_classifier(),
        )
    }

    pub fn from_parts(
        settings: GravitySettings,
        mass_contributors: MassFieldContributors,
        classifier: OrbitalClassifierDefinition,
    ) -> Self {
        Self {
            coordinator: OrbitalCoordinator::new(classifier),
            mass_contributors,
            settings,
            step_error: None,
            pending_step: None,
        }
    }

    pub fn coordinator(&self) -> &OrbitalCoordinator {
        &self.coordinator
    }

    pub fn mass_contributors(&self) -> &MassFieldContributors {
        &self.mass_contributors
    }

    pub fn step_error(&self) -> Option<&OrbitalTransitionError> {
        self.step_error.as_ref()
    }

    pub fn begin_step(&mut self) {
        self.step_error = None;
        self.pending_step = None;
    }

    /// Prepare one scheduled step without changing the hosted simulation state.
    pub fn prepare_step(
        &mut self,
        masses: &[PointMass],
        semantic_state: &OrbitalSemanticStateInstance,
    ) {
        self.begin_step();
        let sources = mass_field_sources(masses, &self.mass_contributors);
        let field_id = FieldId::new(crate::fields::mass::MassField::DEFINITION_ID);
        match self.coordinator.prepare_step(
            semantic_state,
            masses,
            &field_id,
            &sources,
            self.settings,
        ) {
            Ok(prepared) if same_phenomena(masses, &prepared.masses) => {
                self.pending_step = Some(prepared);
            }
            Ok(_) => self.step_error = Some(OrbitalTransitionError::CandidatePhenomenonSetChanged),
            Err(error) => self.step_error = Some(error),
        }
    }

    /// Apply the prepared gravity step to the host's staged ECS candidates.
    pub fn step(
        &mut self,
        masses: &mut [PointMass],
        semantic_state: &mut OrbitalSemanticStateInstance,
    ) {
        self.prepare_step(masses, semantic_state);
        let Ok(prepared) = self.take_step() else {
            return;
        };
        for (current, next) in masses.iter_mut().zip(prepared.masses.iter()) {
            *current = next.clone();
        }
        *semantic_state = prepared.semantic_state.clone();
        self.accept(&prepared);
    }

    /// Consume the candidate produced by the most recent host schedule update.
    pub fn take_step(&mut self) -> Result<PreparedGravityTransition, OrbitalTransitionError> {
        if let Some(error) = &self.step_error {
            return Err(*error);
        }
        let prepared = self
            .pending_step
            .take()
            .ok_or(OrbitalTransitionError::MissingPreparedStep)?;
        Ok(PreparedGravityTransition {
            masses: prepared.masses,
            semantic_state: prepared.semantic_state,
            coordinator: prepared.coordinator,
            mass_contributors: self.mass_contributors.clone(),
        })
    }

    /// Resolve a Phenomenon or mass-membership edit against current orbital state.
    pub fn prepare_mass_edit(
        &self,
        current_masses: &[PointMass],
        current_semantic_state: &OrbitalSemanticStateInstance,
        candidate_masses: Vec<PointMass>,
        next_contributors: MassFieldContributors,
        discontinuity_reason: Option<&str>,
    ) -> Result<PreparedGravityTransition, OrbitalTransitionError> {
        crate::gravity::validate_point_masses(&candidate_masses)?;
        let mut coordinator = self.coordinator.clone();
        let mut semantic_state = current_semantic_state.clone();
        let current_sources = influencing_sources(current_masses, &self.mass_contributors);
        let next_sources = influencing_sources(&candidate_masses, &next_contributors);

        if let Some(reason) = discontinuity_reason {
            coordinator.reset_for_discontinuity(&mut semantic_state, reason);
        } else if current_sources != next_sources {
            let retains_pair = semantic_state.subject().pair().is_some_and(|pair| {
                next_sources.iter().any(|body| body.id() == pair.first)
                    && next_sources.iter().any(|body| body.id() == pair.second)
            });
            if semantic_state.state().active_model == ActiveModel::KeplerTwoBody
                && next_sources.len() > 2
                && retains_pair
            {
                coordinator.note_external_bodies_added(
                    &mut semantic_state,
                    &next_sources,
                    self.settings.gravitational_constant,
                );
            } else {
                coordinator.reset_for_discontinuity(
                    &mut semantic_state,
                    "mass Field source Phenomena edited",
                );
            }
        }

        Ok(PreparedGravityTransition {
            masses: candidate_masses,
            semantic_state,
            coordinator,
            mass_contributors: next_contributors,
        })
    }

    /// Commit transition bookkeeping after the host publishes its ECS candidates.
    pub fn accept(&mut self, prepared: &PreparedGravityTransition) {
        self.coordinator = prepared.coordinator.clone();
        self.mass_contributors = prepared.mass_contributors.clone();
        self.step_error = None;
        self.pending_step = None;
    }

    pub const fn settings(&self) -> GravitySettings {
        self.settings
    }

    pub fn initial_semantic_state_id() -> SemanticStateId {
        SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID)
    }
}

fn same_phenomena(current: &[PointMass], candidate: &[PointMass]) -> bool {
    current.len() == candidate.len()
        && current
            .iter()
            .zip(candidate)
            .all(|(current, candidate)| current.id() == candidate.id())
}

fn influencing_sources(
    masses: &[PointMass],
    contributors: &MassFieldContributors,
) -> Vec<PointMass> {
    mass_field_sources(masses, contributors)
        .into_iter()
        .filter(|mass| mass.state().mass() > 0.0)
        .collect()
}
