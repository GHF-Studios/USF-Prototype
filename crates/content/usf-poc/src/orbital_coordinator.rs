//! POC integration that turns classification into candidate evolution and
//! Semantic-State transitions. The coordinator owns transient recognition,
//! diagnostics, and provenance; the accepted active model remains in the
//! Semantic State and is not duplicated here.

use crate::{
    gravity::{GravitySettings, PointMass},
    gravity_field_integration::sample_unsoftened_field,
    orbit::{OrbitPair, OrbitalElements},
    orbital_evolution::{self, KeplerState},
    transition_error::{OrbitalTransitionError, TransitionStateError},
};
use usf_core::classifier::Classifier;
use usf_core::field::FieldId;

use super::{
    model_selection::{self, KeplerSelection, NBodySelection},
    semantics::{ActiveModel, OrbitalDiagnostics, OrbitalProvenance, OrbitalSemanticStateInstance},
    ClassificationObservation, EllipticPairClassification, OrbitalClassificationInputs,
    OrbitalClassifier, OrbitalClassifierDefinition,
};

/// POC integration coordinator joining classification, model selection, and
/// candidate evolution at the state-transition boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalCoordinator {
    pub classifier: OrbitalClassifier,
    pub diagnostics: OrbitalDiagnostics,
    pub provenance: OrbitalProvenance,
}

/// A complete POC transition candidate. The caller publishes its physical and
/// semantic state together only after preparation succeeds.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedOrbitalStep {
    pub masses: Vec<PointMass>,
    pub coordinator: OrbitalCoordinator,
    pub semantic_state: OrbitalSemanticStateInstance,
}

impl OrbitalCoordinator {
    pub fn new(classifier_definition: OrbitalClassifierDefinition) -> Self {
        Self {
            classifier: OrbitalClassifier::new(classifier_definition),
            diagnostics: OrbitalDiagnostics {
                perturbation_ratio: 0.0,
                reason: "Waiting for stable two-body elliptic motion".into(),
            },
            provenance: OrbitalProvenance {
                simulation_time: 0.0,
                segment_id: 0,
            },
        }
    }

    pub fn model_label(&self, semantic_state: &OrbitalSemanticStateInstance) -> &'static str {
        match semantic_state.state().active_model {
            ActiveModel::SoftenedNBody => "softened-n-body",
            ActiveModel::KeplerTwoBody => "kepler-two-body",
        }
    }

    /// Prepare one physical and semantic transition without changing this
    /// coordinator. The caller owns the publication decision.
    pub fn prepare_step(
        &self,
        semantic_state: &OrbitalSemanticStateInstance,
        masses: &[PointMass],
        source_field: &FieldId,
        sources: &[PointMass],
        settings: GravitySettings,
    ) -> Result<PreparedOrbitalStep, OrbitalTransitionError> {
        ensure_semantic_state_coherence(semantic_state)?;
        let mut coordinator = self.clone();
        let mut semantic_state = semantic_state.clone();
        let masses =
            coordinator.advance(&mut semantic_state, masses, source_field, sources, settings)?;
        ensure_semantic_state_coherence(&semantic_state)?;
        Ok(PreparedOrbitalStep {
            masses,
            coordinator,
            semantic_state,
        })
    }

    /// Candidate elements are derived from the latest state immediately before
    /// a handoff. This mutates only the private candidate in `prepare_step`.
    fn advance(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        masses: &[PointMass],
        source_field: &FieldId,
        sources: &[PointMass],
        settings: GravitySettings,
    ) -> Result<Vec<PointMass>, OrbitalTransitionError> {
        let next = match semantic_state.state().active_model {
            ActiveModel::SoftenedNBody => {
                orbital_evolution::advance_n_body(masses, sources, settings)?
            }
            ActiveModel::KeplerTwoBody => {
                let pair = semantic_state.subject().pair().ok_or(
                    OrbitalTransitionError::InvalidCoordinatorState(
                        TransitionStateError::NoActivePair,
                    ),
                )?;
                match model_selection::during_kepler(
                    pair,
                    semantic_state.subject().source_field(),
                    source_field,
                    masses,
                    sources,
                ) {
                    KeplerSelection::ReturnToNBody(pair) => {
                        // Prepare the replacement before changing the visible
                        // regime so a failed candidate leaves the old orbit.
                        let next = orbital_evolution::advance_n_body(masses, sources, settings)?;
                        let ratio = differential_perturbation_ratio(
                            pair,
                            sources,
                            settings.gravitational_constant,
                        );
                        self.diagnostics.perturbation_ratio = ratio;
                        self.leave_orbit(
                            semantic_state,
                            "external Phenomena require full N-body trajectories; differential influence recorded",
                        );
                        self.provenance.simulation_time += settings.dt;
                        return Ok(next);
                    }
                    KeplerSelection::Continue(pair) => {
                        let elements = semantic_state.state().elements.ok_or(
                            OrbitalTransitionError::InvalidCoordinatorState(
                                TransitionStateError::NoActiveElements,
                            ),
                        )?;
                        let (next, evolved) = orbital_evolution::advance_kepler(
                            KeplerState {
                                pair,
                                elements,
                                barycenter: semantic_state.state().barycenter,
                                barycenter_velocity: semantic_state.state().barycenter_velocity,
                            },
                            masses,
                            settings,
                        )?;
                        semantic_state.state_mut().barycenter = evolved.barycenter;
                        semantic_state.state_mut().elements = Some(evolved.elements);
                        next
                    }
                }
            }
        };

        self.provenance.simulation_time += settings.dt;
        if semantic_state.state().active_model == ActiveModel::SoftenedNBody {
            let observation = if model_selection::has_isolated_two_body_sources(&next, sources) {
                let classified = sources
                    .iter()
                    .filter(|source| source.state().mass > 0.0)
                    .filter_map(|source| next.iter().find(|body| body.id() == source.id()).cloned())
                    .collect::<Vec<_>>();
                self.classifier.classify(&OrbitalClassificationInputs {
                    source_field: source_field.clone(),
                    masses: &classified,
                    gravitational_constant: settings.gravitational_constant,
                })
            } else {
                self.classifier.reset();
                ClassificationObservation::NoCandidate {
                    reason:
                        "Trajectory mode: the mass Field is not an isolated two-body source set"
                            .into(),
                }
            };
            self.diagnostics.perturbation_ratio = 0.0;
            let selection = model_selection::after_n_body(&observation);
            self.diagnostics.reason = observation.reason().to_owned();
            match selection {
                NBodySelection::Continue => {}
                NBodySelection::EnterKepler(classification) => {
                    self.enter_orbit(semantic_state, classification);
                }
            }
        }
        Ok(next)
    }

    pub fn prepare_element_edit(
        &self,
        semantic_state: &OrbitalSemanticStateInstance,
        masses: &[PointMass],
        source_field: &FieldId,
        sources: &[PointMass],
        settings: GravitySettings,
        elements: OrbitalElements,
    ) -> Result<PreparedOrbitalStep, OrbitalTransitionError> {
        ensure_semantic_state_coherence(semantic_state)?;
        let mut coordinator = self.clone();
        let mut semantic_state = semantic_state.clone();
        if semantic_state.state().active_model != ActiveModel::KeplerTwoBody {
            return Err(OrbitalTransitionError::InvalidCoordinatorState(
                TransitionStateError::ElementEditRequiresActiveOrbit,
            ));
        }
        let pair = semantic_state.subject().pair().ok_or(
            OrbitalTransitionError::InvalidCoordinatorState(TransitionStateError::NoActivePair),
        )?;
        if matches!(
            model_selection::during_kepler(
                pair,
                semantic_state.subject().source_field(),
                source_field,
                masses,
                sources,
            ),
            KeplerSelection::ReturnToNBody(_)
        ) {
            return Err(OrbitalTransitionError::InvalidCoordinatorState(
                TransitionStateError::NoActivePair,
            ));
        }
        let current_elements = semantic_state.state().elements.ok_or(
            OrbitalTransitionError::InvalidCoordinatorState(TransitionStateError::NoActiveElements),
        )?;
        let next = orbital_evolution::apply_elements(
            KeplerState {
                pair,
                elements: current_elements,
                barycenter: semantic_state.state().barycenter,
                barycenter_velocity: semantic_state.state().barycenter_velocity,
            },
            masses,
            settings.gravitational_constant,
            elements,
        )?;
        semantic_state.state_mut().elements = Some(elements);
        ensure_semantic_state_coherence(&semantic_state)?;
        coordinator.provenance.segment_id = coordinator.provenance.segment_id.saturating_add(1);
        coordinator.diagnostics.reason = "Orbital elements edited; current state updated".into();
        Ok(PreparedOrbitalStep {
            masses: next,
            coordinator,
            semantic_state,
        })
    }

    fn enter_orbit(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        classification: EllipticPairClassification,
    ) {
        *semantic_state.subject_mut() = super::OrbitalSemanticSubject::Pair {
            source_field: classification.source_field,
            pair: classification.pair,
        };
        let state = semantic_state.state_mut();
        state.active_model = ActiveModel::KeplerTwoBody;
        state.elements = Some(classification.elements);
        state.barycenter = classification.barycenter;
        state.barycenter_velocity = classification.barycenter_velocity;
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    fn leave_orbit(&mut self, semantic_state: &mut OrbitalSemanticStateInstance, reason: &str) {
        *semantic_state.subject_mut() = super::OrbitalSemanticSubject::Universe;
        let state = semantic_state.state_mut();
        state.active_model = ActiveModel::SoftenedNBody;
        state.elements = None;
        self.classifier.reset();
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    pub fn reset_for_discontinuity(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        reason: &str,
    ) {
        *semantic_state.subject_mut() = super::OrbitalSemanticSubject::Universe;
        let state = semantic_state.state_mut();
        state.active_model = ActiveModel::SoftenedNBody;
        state.elements = None;
        self.classifier.reset();
        self.diagnostics.perturbation_ratio = 0.0;
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    pub fn note_external_bodies_added(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        masses: &[PointMass],
        gravitational_constant: f64,
    ) {
        if let Some(pair) = semantic_state.subject().pair() {
            self.diagnostics.perturbation_ratio =
                differential_perturbation_ratio(pair, masses, gravitational_constant);
        }
        self.leave_orbit(
            semantic_state,
            "external Phenomena require full N-body trajectories; differential influence recorded",
        );
    }
}

fn ensure_semantic_state_coherence(
    semantic_state: &OrbitalSemanticStateInstance,
) -> Result<(), OrbitalTransitionError> {
    if semantic_state
        .state()
        .is_coherent_with(semantic_state.subject())
    {
        Ok(())
    } else {
        Err(OrbitalTransitionError::InvalidCoordinatorState(
            TransitionStateError::InconsistentSemanticState,
        ))
    }
}

fn differential_perturbation_ratio(
    pair: OrbitPair,
    masses: &[PointMass],
    gravitational_constant: f64,
) -> f64 {
    let Some(first) = masses.iter().find(|body| body.id() == pair.first) else {
        return f64::INFINITY;
    };
    let Some(second) = masses.iter().find(|body| body.id() == pair.second) else {
        return f64::INFINITY;
    };
    let separation = second
        .state()
        .position
        .subtract(first.state().position)
        .magnitude();
    let reference =
        gravitational_constant * (first.state().mass + second.state().mass) / separation.powi(2);
    if !reference.is_finite() || reference <= f64::MIN_POSITIVE {
        return f64::INFINITY;
    }
    let external_sources = masses
        .iter()
        .filter(|body| body.id() != pair.first && body.id() != pair.second)
        .cloned()
        .collect::<Vec<_>>();
    let first_acceleration = sample_unsoftened_field(
        &external_sources,
        gravitational_constant,
        first.state().position,
    );
    let second_acceleration = sample_unsoftened_field(
        &external_sources,
        gravitational_constant,
        second.state().position,
    );
    let (Ok(first_acceleration), Ok(second_acceleration)) =
        (first_acceleration, second_acceleration)
    else {
        return f64::INFINITY;
    };
    second_acceleration.subtract(first_acceleration).magnitude() / reference
}
