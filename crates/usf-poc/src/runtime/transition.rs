//! POC-owned preparation of one accepted transition.

use crate::{
    orbit::OrbitalCoordinator,
    transition_error::OrbitalTransitionError,
    usf_content::{
        classifiers::mass::MassClassifier,
        fields::mass::MassContribution,
        gravity::{PocGravityKernels, mass_procedure_from_semantic},
        gravity_model::GravitySettings,
        phenomena::point_mass::PointMassBody,
        semantic_states::{
            orbit::OrbitalSemanticStateInstance,
            spherical_mass::{self, SphericalMass, SphericalMassSemanticState},
        },
    },
};
use std::collections::{BTreeMap, BTreeSet};
use usf_core::{classifier::Classifier, field::FieldId, phenomenon::PhenomenonId};

#[path = "transition_fields.rs"]
mod fields;

pub(crate) use fields::{PreparedFieldInstances, prepare_scale_field_instances};

/// One scale's complete POC candidate, including the Fields derived from it.
pub(crate) struct PreparedScaleTransition {
    pub(crate) scale: crate::usf_content::universes::poc::PocScale,
    pub(crate) transition: PreparedPocTransition,
    pub(crate) fields: PreparedFieldInstances,
}

/// Stateful POC mechanisms and update bookkeeping.
#[derive(Clone)]
pub(crate) struct PocTransitionState {
    coordinator: OrbitalCoordinator,
    mass_classifier: MassClassifier,
    settings: GravitySettings,
    mass_baseline_density: f64,
    gravity_baseline_acceleration: crate::math::Vec3,
}

/// A prepared POC transition awaiting destination preflight and publication.
pub(crate) struct PreparedPocTransition {
    pub(crate) mass_changes: Vec<MassParticipantChange>,
    pub(crate) semantic_state: OrbitalSemanticStateInstance,
    pub(crate) coordinator: OrbitalCoordinator,
    mass_classifier: MassClassifier,
    pub(crate) masses: Vec<PointMassBody>,
}

/// A POC-authored accepted change to one logical mass participant and the
/// corresponding Mass Field procedure. The two values are prepared together.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MassParticipantChange {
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
    pub(crate) fn new(
        content: &crate::usf_content::gravity::PocGravityScaleContent,
        local_time_at_epoch: f64,
    ) -> Self {
        let kernels = content.kernels;
        let mut coordinator = OrbitalCoordinator::new(content.classifiers.orbital, kernels);
        coordinator.provenance.simulation_time = local_time_at_epoch;
        Self {
            coordinator,
            mass_classifier: content.classifiers.mass,
            settings: content.gravity,
            mass_baseline_density: content.fields.mass_baseline_density,
            gravity_baseline_acceleration: content.fields.gravity_baseline_acceleration,
        }
    }

    /// Classify initial Field procedures before installing any runtime state.
    /// The classifier instance is retained so any authored working state is
    /// carried into later transitions.
    pub(crate) fn classify_initial_procedures(
        &mut self,
        procedures: &[MassContribution],
    ) -> Result<Vec<SphericalMassSemanticState>, PhenomenonId> {
        procedures
            .iter()
            .map(|procedure| {
                self.mass_classifier
                    .classify(procedure)
                    .map(|state| spherical_mass::instance(procedure.identity, state))
                    .ok_or(procedure.identity)
            })
            .collect()
    }

    pub(crate) fn coordinator(&self) -> &OrbitalCoordinator {
        &self.coordinator
    }

    pub(crate) const fn kernels(&self) -> PocGravityKernels {
        self.coordinator.kernels()
    }

    /// Prepare one detail-scale transition using related-scale sources as
    /// additional Gravity Field procedures. Only the local `masses` are
    /// evolved or classified at this scale.
    pub(crate) fn prepare_step_with_environment(
        &self,
        masses: &[PointMassBody],
        mass_procedures: &[MassContribution],
        semantic_state: &OrbitalSemanticStateInstance,
        external_sources: &[PointMassBody],
        external_procedures: &[(
            crate::usf_content::universes::poc::PocScale,
            MassContribution,
        )],
        baseline_acceleration: crate::math::Vec3,
        local_dt: f64,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        if !local_dt.is_finite() || local_dt <= 0.0 {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        let field_id = FieldId::new(crate::usf_content::fields::mass::MassField::DEFINITION_ID);
        let sources = masses
            .iter()
            .chain(external_sources)
            .cloned()
            .collect::<Vec<_>>();
        let source_procedures = mass_procedures
            .iter()
            .copied()
            .chain(external_procedures.iter().map(|(_, procedure)| *procedure))
            .collect::<Vec<_>>();
        let prepared = self.coordinator.prepare_step(
            semantic_state,
            masses,
            &field_id,
            &sources,
            &source_procedures,
            GravitySettings {
                dt: local_dt,
                ..self.settings
            },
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
            self.mass_classifier,
        )
    }

    /// Resolve a Phenomenon edit by producing a candidate semantic state and
    /// matching Field procedures. The transition still publishes all affected
    /// accepted Semantic State and Phenomenon state together.
    pub(crate) fn prepare_mass_edit(
        &self,
        current_masses: &[PointMassBody],
        current_semantic_state: &OrbitalSemanticStateInstance,
        candidate_masses: Vec<PointMassBody>,
        discontinuity_reason: Option<&str>,
    ) -> Result<PreparedPocTransition, OrbitalTransitionError> {
        crate::usf_content::kernels::n_body_gravity::validate_point_masses(&candidate_masses)
            .map_err(OrbitalTransitionError::Gravity)?;
        let mut coordinator = self.coordinator.clone();
        let mut semantic_state = current_semantic_state.clone();
        if let Some(reason) = discontinuity_reason {
            coordinator.reset_for_discontinuity(&mut semantic_state, reason);
        } else if !same_phenomena(current_masses, &candidate_masses) {
            coordinator
                .reset_for_discontinuity(&mut semantic_state, "mass Field procedure set edited");
        } else if coordinator.active_model()
            == crate::orbit::model_selection::ActiveModel::KeplerTwoBody
            && current_masses != candidate_masses
        {
            coordinator.reset_for_discontinuity(
                &mut semantic_state,
                "PointMass state edited while an elliptic model was active",
            );
        }
        prepared_transition(
            current_masses,
            candidate_masses,
            semantic_state,
            coordinator,
            self.mass_classifier,
        )
    }

    /// Resolve an orbital-elements edit through the POC's active source Field.
    pub(crate) fn prepare_element_edit(
        &self,
        masses: &[PointMassBody],
        semantic_state: &OrbitalSemanticStateInstance,
        elements: crate::usf_content::semantic_states::orbit::OrbitalElements,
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
            self.mass_classifier,
        )
    }

    /// Commit mechanism working memory after the POC publishes the candidate.
    pub(crate) fn accept(&mut self, prepared: &PreparedPocTransition) {
        self.coordinator = prepared.coordinator.clone();
        self.mass_classifier = prepared.mass_classifier;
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
            self.mass_classifier,
        )
    }

    pub(crate) const fn settings(&self) -> GravitySettings {
        self.settings
    }

    pub(crate) const fn mass_baseline_density(&self) -> f64 {
        self.mass_baseline_density
    }

    pub(crate) const fn gravity_baseline_acceleration(&self) -> crate::math::Vec3 {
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
    let mut masses = masses;
    if same_phenomena(current, &masses) {
        let mut changes = Vec::with_capacity(masses.len());
        for (old, body) in current.iter().zip(&mut masses) {
            let (procedure, classified) = classify_body(body, &mut mass_classifier)?;
            *body.state_mut() = classified;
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
    for body in &mut masses {
        if !candidate_ids.insert(body.id()) {
            return Err(OrbitalTransitionError::CandidatePhenomenonSetChanged);
        }
        let (procedure, classified) = classify_body(body, &mut mass_classifier)?;
        *body.state_mut() = classified;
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
    let procedure = mass_procedure_from_semantic(body.id(), body.state());
    let classified = classifier
        .classify(&procedure)
        .ok_or(OrbitalTransitionError::Gravity(
            crate::usf_content::gravity_model::GravityError::InvalidMassContribution,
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
