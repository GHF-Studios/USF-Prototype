//! The POC's one transition owner for physical state, accepted classification,
//! evolution-model state, and the Mass Field relationship.

use crate::{
    fields::integration::mass_field_sources,
    orbit::{model_selection::ActiveModel, OrbitalCoordinator},
    transition_error::OrbitalTransitionError,
    usf_content::{
        kernels::gravity::{self as gravity_kernel, GravitySettings},
        phenomena::point_mass::PointMassBody,
        relations::mass_field_sources::MassFieldSources,
        semantic_states::orbit::OrbitalSemanticStateInstance,
        universes::poc::PocUniverseDefinition,
    },
};
use usf_core::field::FieldId;

#[path = "transition_fields.rs"]
mod fields;

pub(crate) use fields::{prepare_field_instances, PreparedFieldInstances};

/// Mutable state used by the POC's gravity evolution and orbit classification.
/// The POC's USF ECS integration stores this value in its transition resource.
#[derive(Clone)]
pub struct PocTransitionState {
    coordinator: OrbitalCoordinator,
    mass_sources: MassFieldSources,
    settings: GravitySettings,
    step_error: Option<OrbitalTransitionError>,
}

/// A prepared POC transition awaiting Field preflight and publication.
pub struct PreparedPocTransition {
    pub masses: Vec<PointMassBody>,
    pub semantic_state: OrbitalSemanticStateInstance,
    pub coordinator: OrbitalCoordinator,
    pub mass_sources: MassFieldSources,
}

impl PocTransitionState {
    pub fn new(definition: &PocUniverseDefinition) -> Self {
        Self {
            coordinator: OrbitalCoordinator::new(definition.orbital_classifier()),
            mass_sources: definition.mass_sources().clone(),
            settings: definition.settings(),
            step_error: None,
        }
    }

    pub fn coordinator(&self) -> &OrbitalCoordinator {
        &self.coordinator
    }

    pub fn mass_sources(&self) -> &MassFieldSources {
        &self.mass_sources
    }

    pub fn step_error(&self) -> Option<&OrbitalTransitionError> {
        self.step_error.as_ref()
    }

    /// Prepare one transition without changing hosted state or coordinator state.
    pub(crate) fn prepare_step(
        &self,
        masses: &[PointMassBody],
        semantic_state: &OrbitalSemanticStateInstance,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        let sources = mass_field_sources(masses, &self.mass_sources);
        let field_id = FieldId::new(crate::usf_content::fields::mass::MassField::DEFINITION_ID);
        let prepared = self.coordinator.prepare_step(
            semantic_state,
            masses,
            &field_id,
            &sources,
            self.settings,
        )?;
        if !same_phenomena(masses, &prepared.masses) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        Ok(PreparedPocTransition {
            masses: prepared.masses,
            semantic_state: prepared.semantic_state,
            coordinator: prepared.coordinator,
            mass_sources: self.mass_sources.clone(),
        })
    }

    /// Resolve a Phenomenon or mass-membership edit against current orbital state.
    pub fn prepare_mass_edit(
        &self,
        current_masses: &[PointMassBody],
        current_semantic_state: &OrbitalSemanticStateInstance,
        candidate_masses: Vec<PointMassBody>,
        next_sources: MassFieldSources,
        discontinuity_reason: Option<&str>,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        gravity_kernel::validate_point_masses(&candidate_masses)?;
        let mut coordinator = self.coordinator.clone();
        let mut semantic_state = current_semantic_state.clone();
        let current_sources = influencing_sources(current_masses, &self.mass_sources);
        let next_influencing_sources = influencing_sources(&candidate_masses, &next_sources);

        if let Some(reason) = discontinuity_reason {
            coordinator.reset_for_discontinuity(&mut semantic_state, reason);
        } else if current_sources != next_influencing_sources {
            let retains_pair = semantic_state.subject().pair().is_some_and(|pair| {
                next_influencing_sources
                    .iter()
                    .any(|body| body.id() == pair.first)
                    && next_influencing_sources
                        .iter()
                        .any(|body| body.id() == pair.second)
            });
            if coordinator.active_model() == ActiveModel::KeplerTwoBody
                && next_influencing_sources.len() > 2
                && retains_pair
            {
                coordinator.note_external_bodies_added(
                    &mut semantic_state,
                    &next_influencing_sources,
                    self.settings.gravitational_constant,
                );
            } else {
                coordinator.reset_for_discontinuity(
                    &mut semantic_state,
                    "mass Field source Phenomena edited",
                );
            }
        }

        Ok(PreparedPocTransition {
            masses: candidate_masses,
            semantic_state,
            coordinator,
            mass_sources: next_sources,
        })
    }

    /// Resolve an orbital-elements edit through the POC's active source Field
    /// and transition policy, returning the same candidate shape as other
    /// accepted-state changes.
    pub(crate) fn prepare_element_edit(
        &self,
        masses: &[PointMassBody],
        semantic_state: &OrbitalSemanticStateInstance,
        elements: crate::orbit::mechanics::OrbitalElements,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        let sources = mass_field_sources(masses, &self.mass_sources);
        let field_id = FieldId::new(crate::usf_content::fields::mass::MassField::DEFINITION_ID);
        let prepared = self.coordinator.prepare_element_edit(
            semantic_state,
            masses,
            &field_id,
            &sources,
            self.settings,
            elements,
        )?;
        if !same_phenomena(masses, &prepared.masses) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        Ok(PreparedPocTransition {
            masses: prepared.masses,
            semantic_state: prepared.semantic_state,
            coordinator: prepared.coordinator,
            mass_sources: self.mass_sources.clone(),
        })
    }

    /// Commit coordinator bookkeeping after the POC publishes its candidates.
    pub(crate) fn accept(&mut self, prepared: PreparedPocTransition) {
        self.coordinator = prepared.coordinator;
        self.mass_sources = prepared.mass_sources;
        self.step_error = None;
    }

    pub(crate) fn record_transition_error(&mut self, error: OrbitalTransitionError) {
        self.step_error = Some(error);
    }

    pub const fn settings(&self) -> GravitySettings {
        self.settings
    }
}

fn same_phenomena(current: &[PointMassBody], candidate: &[PointMassBody]) -> bool {
    current.len() == candidate.len()
        && current
            .iter()
            .zip(candidate)
            .all(|(current, candidate)| current.id() == candidate.id())
}

fn influencing_sources(masses: &[PointMassBody], sources: &MassFieldSources) -> Vec<PointMassBody> {
    mass_field_sources(masses, sources)
        .into_iter()
        .filter(|mass| mass.state().mass().is_some_and(|mass| mass > 0.0))
        .collect()
}
