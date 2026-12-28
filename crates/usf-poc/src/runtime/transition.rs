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
            spherical_mass::{self, SphericalMass, SphericalMassSemanticState},
        },
        universes::poc::PocUniverseDefinition,
    },
};
use std::collections::{BTreeMap, BTreeSet};
use usf_core::{classifier::Classifier, field::FieldId};

#[path = "transition_fields.rs"]
mod fields;

pub(crate) use fields::{PreparedFieldInstances, prepare_field_instances};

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
    pub mass_changes: Vec<MassParticipantChange>,
    pub semantic_state: OrbitalSemanticStateInstance,
    pub coordinator: OrbitalCoordinator,
    mass_classifier: MassClassifier,
    pub masses: Vec<PointMassBody>,
}

/// A POC-authored accepted change to one logical mass participant and the
/// corresponding Mass Field procedure. The two values are prepared together.
#[derive(Clone, Debug, PartialEq)]
pub enum MassParticipantChange {
    Upsert {
        semantic_state: SphericalMassSemanticState,
        procedure: MassContribution,
    },
    Remove {
        phenomenon_id: usf_core::phenomenon::PhenomenonId,
    },
}

impl MassParticipantChange {
    fn identity(&self) -> usf_core::phenomenon::PhenomenonId {
        match self {
            Self::Upsert { semantic_state, .. } => *semantic_state.subject(),
            Self::Remove { phenomenon_id } => *phenomenon_id,
        }
    }
}

impl PreparedPocTransition {
    /// Apply the prepared changes to the currently accepted Mass Field
    /// procedures. Unchanged procedures retain their existing values.
    pub(crate) fn procedures_after(
        &self,
        current: &[MassContribution],
    ) -> Result<Vec<MassContribution>, OrbitalTransitionError> {
        if self.mass_changes.len() == current.len()
            && self
                .mass_changes
                .iter()
                .zip(current)
                .all(|(change, existing)| {
                    matches!(change, MassParticipantChange::Upsert { procedure, .. }
                        if procedure.identity == existing.identity)
                })
        {
            return Ok(self
                .mass_changes
                .iter()
                .map(|change| match change {
                    MassParticipantChange::Upsert { procedure, .. } => *procedure,
                    MassParticipantChange::Remove { .. } => {
                        unreachable!("the full replacement fast path contains only upserts")
                    }
                })
                .collect());
        }

        let mut procedures = BTreeMap::new();
        for procedure in current {
            if procedures.insert(procedure.identity, *procedure).is_some() {
                return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
            }
        }
        let mut changed = BTreeSet::new();
        for change in &self.mass_changes {
            let id = change.identity();
            if !changed.insert(id) {
                return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
            }
            match change {
                MassParticipantChange::Upsert { procedure, .. } => {
                    if procedure.identity != id {
                        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
                    }
                    procedures.insert(id, *procedure);
                }
                MassParticipantChange::Remove { .. } => {
                    if procedures.remove(&id).is_none() {
                        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
                    }
                }
            }
        }
        Ok(procedures.into_values().collect())
    }
}

impl PocTransitionState {
    pub fn new(
        definition: &PocUniverseDefinition,
        scale: crate::usf_content::universes::poc::PocScale,
    ) -> Self {
        let scale_content = definition
            .scale_content(scale)
            .expect("POC scale domain exists");
        let mut coordinator = OrbitalCoordinator::new(definition.orbital_classifier_at(scale));
        coordinator.provenance.simulation_time = scale_content
            .spacetime
            .local_time(0.0)
            .expect("validated POC clock maps canonical epoch zero");
        Self {
            coordinator,
            mass_classifier: definition.mass_classifier_at(scale),
            settings: definition.settings_at(scale),
            mass_baseline_density: definition
                .scale_content(scale)
                .expect("POC scale domain exists")
                .fields
                .mass_baseline_density,
            gravity_baseline_acceleration: definition
                .scale_content(scale)
                .expect("POC scale domain exists")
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
        self.prepare_step_with_environment(
            masses,
            semantic_state,
            &[],
            self.gravity_baseline_acceleration,
        )
    }

    /// Prepare one detail-scale transition using related-scale sources as
    /// additional Gravity Field procedures. Only the local `masses` are
    /// evolved or classified at this scale.
    pub(crate) fn prepare_step_with_environment(
        &self,
        masses: &[PointMassBody],
        semantic_state: &OrbitalSemanticStateInstance,
        external_sources: &[PointMassBody],
        baseline_acceleration: crate::math::Vec3,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        let field_id = FieldId::new(crate::usf_content::fields::mass::MassField::DEFINITION_ID);
        let sources = masses
            .iter()
            .chain(external_sources)
            .cloned()
            .collect::<Vec<_>>();
        let prepared = self.coordinator.prepare_step(
            semantic_state,
            masses,
            &field_id,
            &sources,
            self.settings,
            baseline_acceleration,
        )?;
        if !same_phenomena(masses, &prepared.masses) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        prepared_transition(
            masses,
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
            current_masses,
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
            masses,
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

    /// Finish a multi-substep candidate against the originally accepted state.
    /// The caller accumulates all local substeps on a private clone, then this
    /// rebuilds the final delta relative to the live ECS participants.
    pub(crate) fn finish_candidate(
        &self,
        current: &[PointMassBody],
        masses: Vec<PointMassBody>,
        semantic_state: OrbitalSemanticStateInstance,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        prepared_transition(
            current,
            masses,
            semantic_state,
            self.coordinator.clone(),
            self.mass_classifier.clone(),
        )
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
    current: &[PointMassBody],
    masses: Vec<PointMassBody>,
    semantic_state: OrbitalSemanticStateInstance,
    coordinator: OrbitalCoordinator,
    mut mass_classifier: MassClassifier,
) -> Result<PreparedPocTransition, OrbitalTransitionError> {
    if same_phenomena(current, &masses) {
        let mut changes = Vec::with_capacity(masses.len());
        for (old, body) in current.iter().zip(&masses) {
            let (procedure, classified) = classify_body(body, &mut mass_classifier)?;
            if old.state() != &classified {
                changes.push(MassParticipantChange::Upsert {
                    semantic_state: spherical_mass::instance(body.id(), classified),
                    procedure,
                });
            }
        }
        return Ok(PreparedPocTransition {
            masses,
            mass_changes: changes,
            semantic_state,
            coordinator,
            mass_classifier,
        });
    }

    let current_len = current.len();
    let current = current
        .iter()
        .map(|body| (body.id(), body.state()))
        .collect::<BTreeMap<_, _>>();
    if current.len() != current_len {
        return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
    }
    let mut changes = Vec::new();
    let mut candidate_ids = BTreeSet::new();
    for body in &masses {
        if !candidate_ids.insert(body.id()) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        let (procedure, classified) = classify_body(body, &mut mass_classifier)?;
        if current
            .get(&body.id())
            .is_none_or(|old| **old != classified)
        {
            changes.push(MassParticipantChange::Upsert {
                semantic_state: spherical_mass::instance(body.id(), classified),
                procedure,
            });
        }
    }
    for id in current.keys() {
        if !candidate_ids.contains(id) {
            changes.push(MassParticipantChange::Remove { phenomenon_id: *id });
        }
    }
    Ok(PreparedPocTransition {
        masses,
        mass_changes: changes,
        semantic_state,
        coordinator,
        mass_classifier,
    })
}

fn classify_body(
    body: &PointMassBody,
    classifier: &mut MassClassifier,
) -> Result<(MassContribution, SphericalMass), OrbitalTransitionError> {
    let state = *body.state();
    let procedure = MassContribution {
        identity: body.id(),
        position: state.position,
        velocity: state.velocity,
        radius: state.radius,
        average_density: state.average_density,
    };
    let classified = classifier
        .classify(&procedure)
        .ok_or(OrbitalTransitionError::Gravity(
            crate::usf_content::kernels::gravity::GravityError::InvalidMassContribution,
        ))?;
    Ok((procedure, classified))
}

fn same_phenomena(current: &[PointMassBody], candidate: &[PointMassBody]) -> bool {
    current.len() == candidate.len()
        && current
            .iter()
            .zip(candidate)
            .all(|(current, candidate)| current.id() == candidate.id())
}
