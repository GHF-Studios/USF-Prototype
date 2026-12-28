//! POC-owned preparation of one accepted transition.

use crate::{
    orbit::OrbitalCoordinator,
    transition_error::OrbitalTransitionError,
    usf_content::{
        classifiers::mass::MassClassifier,
        fields::mass::MassContribution,
        kernels::gravity::GravitySettings,
        phenomena::point_mass::PointMassBody,
        semantic_states::{
            orbit::OrbitalSemanticStateInstance,
            spherical_mass::{self, SphericalMassSemanticState},
        },
        universes::poc::PocUniverseDefinition,
    },
};
use usf_core::{classifier::Classifier, field::FieldId};

#[path = "transition_fields.rs"]
mod fields;

pub(crate) use fields::{prepare_field_instances, PreparedFieldInstances};

/// Stateful POC mechanisms and update bookkeeping.
#[derive(Clone)]
pub struct PocTransitionState {
    coordinator: OrbitalCoordinator,
    mass_classifier: MassClassifier,
    settings: GravitySettings,
    mass_baseline_density: f64,
    gravity_baseline_acceleration: crate::math::Vec3,
}

/// A prepared POC transition awaiting destination preflight and publication.
pub struct PreparedPocTransition {
    pub masses: Vec<PointMassBody>,
    pub mass_semantic_states: Vec<SphericalMassSemanticState>,
    pub mass_procedures: Vec<MassContribution>,
    pub semantic_state: OrbitalSemanticStateInstance,
    pub coordinator: OrbitalCoordinator,
    mass_classifier: MassClassifier,
}

impl PocTransitionState {
    pub fn new(definition: &PocUniverseDefinition) -> Self {
        Self {
            coordinator: OrbitalCoordinator::new(definition.orbital_classifier()),
            mass_classifier: definition.mass_classifier(),
            settings: definition.settings(),
            mass_baseline_density: definition.content().fields.mass_baseline_density,
            gravity_baseline_acceleration: definition
                .content()
                .fields
                .gravity_baseline_acceleration,
        }
    }

    /// Classify initial Field procedures before installing any runtime state.
    /// The classifier instance is retained so any authored working state is
    /// carried into later transitions.
    pub(crate) fn classify_initial_procedures(
        &mut self,
        procedures: &[MassContribution],
    ) -> Result<Vec<SphericalMassSemanticState>, OrbitalTransitionError> {
        procedures
            .iter()
            .map(|procedure| {
                self.mass_classifier
                    .classify(procedure)
                    .map(|state| spherical_mass::instance(procedure.identity, state))
                    .ok_or(OrbitalTransitionError::Gravity(
                        crate::usf_content::kernels::gravity::GravityError::InvalidMassContribution,
                    ))
            })
            .collect()
    }

    pub fn coordinator(&self) -> &OrbitalCoordinator {
        &self.coordinator
    }

    /// Prepare one transition from accepted semantic state. Classify the
    /// candidate procedures before publishing any participant.
    pub(crate) fn prepare_step(
        &self,
        masses: &[PointMassBody],
        semantic_state: &OrbitalSemanticStateInstance,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        let field_id = FieldId::new(crate::usf_content::fields::mass::MassField::DEFINITION_ID);
        let prepared = self.coordinator.prepare_step(
            semantic_state,
            masses,
            &field_id,
            masses,
            self.settings,
            self.gravity_baseline_acceleration,
        )?;
        if !same_phenomena(masses, &prepared.masses) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        prepared_transition(
            prepared.masses,
            prepared.semantic_state,
            prepared.coordinator,
            self.mass_classifier.clone(),
        )
    }

    /// Resolve a Phenomenon edit by producing a candidate semantic state and
    /// matching Field procedures. The transition still publishes all affected
    /// accepted Semantic State and Phenomenon state together.
    pub fn prepare_mass_edit(
        &self,
        current_masses: &[PointMassBody],
        current_semantic_state: &OrbitalSemanticStateInstance,
        candidate_masses: Vec<PointMassBody>,
        discontinuity_reason: Option<&str>,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        crate::usf_content::kernels::gravity::validate_point_masses(&candidate_masses)
            .map_err(OrbitalTransitionError::Gravity)?;
        let mut coordinator = self.coordinator.clone();
        let mut semantic_state = current_semantic_state.clone();
        if let Some(reason) = discontinuity_reason {
            coordinator.reset_for_discontinuity(&mut semantic_state, reason);
        } else if !same_phenomena(current_masses, &candidate_masses) {
            coordinator
                .reset_for_discontinuity(&mut semantic_state, "mass Field procedure set edited");
        }
        prepared_transition(
            candidate_masses,
            semantic_state,
            coordinator,
            self.mass_classifier.clone(),
        )
    }

    /// Resolve an orbital-elements edit through the POC's active source Field.
    pub(crate) fn prepare_element_edit(
        &self,
        masses: &[PointMassBody],
        semantic_state: &OrbitalSemanticStateInstance,
        elements: crate::orbit::mechanics::OrbitalElements,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        let field_id = FieldId::new(crate::usf_content::fields::mass::MassField::DEFINITION_ID);
        let prepared = self.coordinator.prepare_element_edit(
            semantic_state,
            masses,
            &field_id,
            masses,
            self.settings,
            elements,
        )?;
        if !same_phenomena(masses, &prepared.masses) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        prepared_transition(
            prepared.masses,
            prepared.semantic_state,
            prepared.coordinator,
            self.mass_classifier.clone(),
        )
    }

    /// Commit mechanism working memory after the POC publishes the candidate.
    pub(crate) fn accept(&mut self, prepared: &PreparedPocTransition) {
        self.coordinator = prepared.coordinator.clone();
        self.mass_classifier = prepared.mass_classifier.clone();
    }

    pub const fn settings(&self) -> GravitySettings {
        self.settings
    }

    pub const fn mass_baseline_density(&self) -> f64 {
        self.mass_baseline_density
    }

    pub const fn gravity_baseline_acceleration(&self) -> crate::math::Vec3 {
        self.gravity_baseline_acceleration
    }
}

fn prepared_transition(
    masses: Vec<PointMassBody>,
    semantic_state: OrbitalSemanticStateInstance,
    coordinator: OrbitalCoordinator,
    mut mass_classifier: MassClassifier,
) -> Result<PreparedPocTransition, OrbitalTransitionError> {
    let mut mass_semantic_states = Vec::with_capacity(masses.len());
    let mut mass_procedures = Vec::with_capacity(masses.len());
    for body in &masses {
        let state = *body.state();
        let procedure = MassContribution {
            identity: body.id(),
            position: state.position,
            velocity: state.velocity,
            radius: state.radius,
            average_density: state.average_density,
        };
        let classified =
            mass_classifier
                .classify(&procedure)
                .ok_or(OrbitalTransitionError::Gravity(
                    crate::usf_content::kernels::gravity::GravityError::InvalidMassContribution,
                ))?;
        mass_procedures.push(procedure);
        mass_semantic_states.push(spherical_mass::instance(body.id(), classified));
    }
    Ok(PreparedPocTransition {
        masses,
        mass_semantic_states,
        mass_procedures,
        semantic_state,
        coordinator,
        mass_classifier,
    })
}

fn same_phenomena(current: &[PointMassBody], candidate: &[PointMassBody]) -> bool {
    current.len() == candidate.len()
        && current
            .iter()
            .zip(candidate)
            .all(|(current, candidate)| current.id() == candidate.id())
}
