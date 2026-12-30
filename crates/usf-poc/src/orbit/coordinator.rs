//! POC integration joining classification, model selection, and candidate
//! evolution. Accepted classifications live in Semantic State; the selected
//! evolution model is coordinator state. Both advance through one prepared
//! transition.

use super::evolution;
use crate::{
    transition_error::{PocTransitionError, TransitionStateError},
    usf_content::{
        fields::mass::MassContribution,
        gravity::PocGravityKernels,
        gravity_model::{GravityError, GravitySettings},
        kernels::gravity::GravityKernel,
        kernels::kepler_pair_evolution::KeplerPairState,
        phenomena::point_mass::PointMassBody,
        semantic_states::orbit::{OrbitPair, OrbitalElements},
    },
};
use usf_core::classifier::Classifier;
use usf_core::field::{Field, FieldId};

use super::model_selection::{
    self as model_selection, ActiveModel, KeplerSelection, NBodySelection,
};
use crate::usf_content::classifiers::orbit::{
    EllipticPairClassification, OrbitalClassificationInputs, OrbitalClassifier,
    OrbitalClassifierDefinition,
};
use crate::usf_content::semantic_states::orbit::{
    OrbitalClassification, OrbitalClassificationSubject, OrbitalSemanticStateInstance,
};

/// Runtime diagnostics about an orbital classification process. This is not
/// part of the accepted orbital Semantic State value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OrbitalDiagnostics {
    /// Differential external acceleration divided by the pair's mutual
    /// acceleration when a pair was evaluated; `None` means no pair metric
    /// was computed for this observation.
    pub(crate) perturbation_ratio: Option<f64>,
    pub(crate) reason: String,
}

/// Runtime time and trajectory-segment provenance for the coordinator.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OrbitalProvenance {
    pub(crate) simulation_time: f64,
    pub(crate) segment_id: u64,
}

/// POC integration coordinator joining classification, model selection, and
/// candidate evolution at the state-transition boundary.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OrbitalCoordinator {
    pub(crate) classifier: OrbitalClassifier,
    kernels: PocGravityKernels,
    pub(crate) diagnostics: OrbitalDiagnostics,
    pub(crate) provenance: OrbitalProvenance,
    active_model: ActiveModel,
}

/// A complete POC transition candidate. The caller publishes physical state,
/// accepted classification, selected model, classifier memory, and dependent
/// Fields together only after preparation succeeds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreparedOrbitalStep {
    pub(crate) masses: Vec<PointMassBody>,
    pub(crate) coordinator: OrbitalCoordinator,
    pub(crate) semantic_state: OrbitalSemanticStateInstance,
}

impl OrbitalCoordinator {
    pub(crate) fn new(
        classifier_definition: OrbitalClassifierDefinition,
        kernels: PocGravityKernels,
    ) -> Self {
        Self {
            classifier: OrbitalClassifier::new(classifier_definition),
            kernels,
            diagnostics: OrbitalDiagnostics {
                perturbation_ratio: None,
                reason: "Waiting for stable two-body elliptic motion".into(),
            },
            provenance: OrbitalProvenance {
                simulation_time: 0.0,
                segment_id: 0,
            },
            active_model: ActiveModel::SoftenedNBody,
        }
    }

    pub(crate) const fn active_model(&self) -> ActiveModel {
        self.active_model
    }

    pub(crate) const fn active_kernel_definition_id(&self) -> &'static str {
        match self.active_model {
            ActiveModel::SoftenedNBody => {
                crate::usf_content::kernels::n_body_gravity::DEFINITION_ID
            }
            ActiveModel::KeplerTwoBody => {
                crate::usf_content::kernels::kepler_pair_evolution::DEFINITION_ID
            }
        }
    }

    pub(crate) const fn kernels(&self) -> PocGravityKernels {
        self.kernels
    }

    pub(crate) const fn n_body_kernel(
        &self,
    ) -> crate::usf_content::kernels::n_body_gravity::NBodyGravityKernel {
        self.kernels.evolve_n_body
    }

    pub(crate) const fn gravity_field_kernel(
        &self,
    ) -> crate::usf_content::kernels::gravity::GravityKernel {
        self.kernels.derive_field
    }

    pub(crate) const fn kepler_kernel(
        &self,
    ) -> crate::usf_content::kernels::kepler_pair_evolution::KeplerPairEvolutionKernel {
        self.kernels.evolve_elliptic_pair
    }

    /// Validate the POC's current policy coupling between a classification
    /// and its selected evolution model before publishing either one.
    pub(crate) fn is_coherent_with(&self, semantic_state: &OrbitalSemanticStateInstance) -> bool {
        let classification_is_orbit = matches!(
            semantic_state.state(),
            OrbitalClassification::EllipticPair { .. }
        );
        let model_is_kepler = self.active_model == ActiveModel::KeplerTwoBody;
        semantic_state
            .state()
            .is_coherent_with(semantic_state.subject())
            && classification_is_orbit == model_is_kepler
    }

    /// Prepare one physical and semantic transition without changing this
    /// coordinator. The caller owns the publication decision.
    pub(crate) fn prepare_step(
        &self,
        semantic_state: &OrbitalSemanticStateInstance,
        masses: &[PointMassBody],
        source_field: &FieldId,
        sources: &[PointMassBody],
        source_procedures: &[MassContribution],
        settings: GravitySettings,
        baseline_acceleration: crate::math::Vec3,
    ) -> Result<PreparedOrbitalStep, PocTransitionError> {
        ensure_transition_coherence(self, semantic_state)?;
        let mut coordinator = self.clone();
        let mut semantic_state = semantic_state.clone();
        let masses = coordinator.advance(
            &mut semantic_state,
            masses,
            source_field,
            sources,
            source_procedures,
            settings,
            baseline_acceleration,
        )?;
        ensure_transition_coherence(&coordinator, &semantic_state)?;
        Ok(PreparedOrbitalStep {
            masses,
            coordinator,
            semantic_state,
        })
    }

    /// Advance a private prediction copy in place.
    ///
    /// Unlike `prepare_step`, this does not stage a second copy of the
    /// coordinator and Semantic State. The caller owns these values as
    /// prediction-only state, so a failed preview can simply be discarded.
    pub(crate) fn advance_prediction(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        masses: &[PointMassBody],
        source_field: &FieldId,
        sources: &[PointMassBody],
        source_procedures: &[MassContribution],
        settings: GravitySettings,
        baseline_acceleration: crate::math::Vec3,
    ) -> Result<Vec<PointMassBody>, PocTransitionError> {
        ensure_transition_coherence(self, semantic_state)?;
        let next = self.advance(
            semantic_state,
            masses,
            source_field,
            sources,
            source_procedures,
            settings,
            baseline_acceleration,
        )?;
        ensure_transition_coherence(self, semantic_state)?;
        Ok(next)
    }

    /// Candidate elements are derived from the latest state immediately before
    /// a handoff. This mutates only the private candidate in `prepare_step`.
    fn advance(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        masses: &[PointMassBody],
        source_field: &FieldId,
        sources: &[PointMassBody],
        source_procedures: &[MassContribution],
        settings: GravitySettings,
        baseline_acceleration: crate::math::Vec3,
    ) -> Result<Vec<PointMassBody>, PocTransitionError> {
        if self.active_model == ActiveModel::KeplerTwoBody {
            return self.advance_kepler(
                semantic_state,
                masses,
                source_field,
                sources,
                source_procedures,
                settings,
                baseline_acceleration,
            );
        }

        let next = evolution::advance_n_body(
            self.kernels.evolve_n_body,
            self.kernels.derive_field,
            masses,
            source_procedures,
            settings,
            baseline_acceleration,
        )?;
        self.provenance.simulation_time += settings.dt;
        self.classify_n_body_step(semantic_state, source_field, sources, settings, &next);
        Ok(next)
    }

    fn advance_kepler(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        masses: &[PointMassBody],
        source_field: &FieldId,
        sources: &[PointMassBody],
        source_procedures: &[MassContribution],
        settings: GravitySettings,
        baseline_acceleration: crate::math::Vec3,
    ) -> Result<Vec<PointMassBody>, PocTransitionError> {
        let pair =
            semantic_state
                .subject()
                .pair()
                .ok_or(PocTransitionError::InvalidCoordinatorState(
                    TransitionStateError::NoActivePair,
                ))?;
        match model_selection::during_kepler(
            pair,
            semantic_state.subject().source_field(),
            source_field,
            masses,
            sources,
        ) {
            KeplerSelection::ReturnToNBody(pair) => {
                // Build the replacement first: failure leaves the orbit active.
                let next = evolution::advance_n_body(
                    self.kernels.evolve_n_body,
                    self.kernels.derive_field,
                    masses,
                    source_procedures,
                    settings,
                    baseline_acceleration,
                )?;
                self.diagnostics.perturbation_ratio = Some(differential_perturbation_ratio(
                    pair,
                    sources,
                    source_procedures,
                    settings.gravitational_constant,
                    baseline_acceleration,
                    &mut self.kernels.derive_field,
                ));
                self.leave_orbit(
                    semantic_state,
                    "external Phenomena require full N-body trajectories; differential influence recorded",
                );
                self.provenance.simulation_time += settings.dt;
                Ok(next)
            }
            KeplerSelection::Continue(pair) => {
                let OrbitalClassification::EllipticPair {
                    elements,
                    barycenter,
                    barycenter_velocity,
                } = semantic_state.state()
                else {
                    return Err(PocTransitionError::InvalidCoordinatorState(
                        TransitionStateError::NoActiveElements,
                    ));
                };
                let (next, evolved) = evolution::advance_kepler(
                    self.kernels.evolve_elliptic_pair,
                    self.kernels.derive_field,
                    KeplerPairState {
                        pair,
                        elements: *elements,
                        barycenter: *barycenter,
                        barycenter_velocity: *barycenter_velocity,
                    },
                    masses,
                    source_procedures,
                    settings,
                    baseline_acceleration,
                )?;
                if let OrbitalClassification::EllipticPair {
                    elements,
                    barycenter,
                    barycenter_velocity,
                } = semantic_state.state_mut()
                {
                    *elements = evolved.elements;
                    *barycenter = evolved.barycenter;
                    *barycenter_velocity = evolved.barycenter_velocity;
                }
                self.provenance.simulation_time += settings.dt;
                Ok(next)
            }
        }
    }

    fn classify_n_body_step(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        source_field: &FieldId,
        sources: &[PointMassBody],
        settings: GravitySettings,
        next: &[PointMassBody],
    ) {
        let isolated_pair = model_selection::has_isolated_two_body_sources(next, sources);
        if !isolated_pair {
            self.classifier.reset();
            self.diagnostics.perturbation_ratio = None;
            const TRAJECTORY_REASON: &str =
                "Trajectory mode: the mass Field is not an isolated two-body source set";
            if self.diagnostics.reason != TRAJECTORY_REASON {
                self.diagnostics.reason.clear();
                self.diagnostics.reason.push_str(TRAJECTORY_REASON);
            }
            return;
        }
        let classified = sources
            .iter()
            .filter(|source| source.state().mass().is_some_and(|mass| mass > 0.0))
            .filter_map(|source| next.iter().find(|body| body.id() == source.id()).cloned())
            .collect::<Vec<_>>();
        let observation = self.classifier.classify(&OrbitalClassificationInputs {
            source_field: source_field.clone(),
            masses: &classified,
            gravitational_constant: settings.gravitational_constant,
        });

        self.diagnostics.perturbation_ratio = Some(0.0);
        self.diagnostics.reason = observation.reason().to_owned();
        match model_selection::after_n_body(&observation) {
            NBodySelection::Continue => {}
            NBodySelection::EnterKepler(classification) => {
                self.enter_orbit(semantic_state, classification);
            }
        }
    }

    pub(crate) fn prepare_element_edit(
        &self,
        semantic_state: &OrbitalSemanticStateInstance,
        masses: &[PointMassBody],
        source_field: &FieldId,
        sources: &[PointMassBody],
        settings: GravitySettings,
        elements: OrbitalElements,
    ) -> Result<PreparedOrbitalStep, PocTransitionError> {
        ensure_transition_coherence(self, semantic_state)?;
        let mut coordinator = self.clone();
        let mut semantic_state = semantic_state.clone();
        if coordinator.active_model != ActiveModel::KeplerTwoBody {
            return Err(PocTransitionError::InvalidCoordinatorState(
                TransitionStateError::ElementEditRequiresActiveOrbit,
            ));
        }
        let pair =
            semantic_state
                .subject()
                .pair()
                .ok_or(PocTransitionError::InvalidCoordinatorState(
                    TransitionStateError::NoActivePair,
                ))?;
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
            return Err(PocTransitionError::InvalidCoordinatorState(
                TransitionStateError::NoActivePair,
            ));
        }
        let OrbitalClassification::EllipticPair {
            elements: current_elements,
            barycenter,
            barycenter_velocity,
        } = semantic_state.state()
        else {
            return Err(PocTransitionError::InvalidCoordinatorState(
                TransitionStateError::NoActiveElements,
            ));
        };
        let next = evolution::apply_elements(
            coordinator.kernels.evolve_elliptic_pair,
            KeplerPairState {
                pair,
                elements: *current_elements,
                barycenter: *barycenter,
                barycenter_velocity: *barycenter_velocity,
            },
            masses,
            settings.gravitational_constant,
            elements,
        )?;
        if let OrbitalClassification::EllipticPair {
            elements: current_elements,
            ..
        } = semantic_state.state_mut()
        {
            *current_elements = elements;
        }
        ensure_transition_coherence(&coordinator, &semantic_state)?;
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
        *semantic_state.subject_mut() = OrbitalClassificationSubject::Pair {
            source_field: classification.source_field,
            pair: classification.pair,
        };
        *semantic_state.state_mut() = OrbitalClassification::EllipticPair {
            elements: classification.elements,
            barycenter: classification.barycenter,
            barycenter_velocity: classification.barycenter_velocity,
        };
        self.active_model = ActiveModel::KeplerTwoBody;
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    fn leave_orbit(&mut self, semantic_state: &mut OrbitalSemanticStateInstance, reason: &str) {
        *semantic_state.subject_mut() = OrbitalClassificationSubject::Universe;
        *semantic_state.state_mut() = OrbitalClassification::GravitationalTrajectory;
        self.active_model = ActiveModel::SoftenedNBody;
        self.classifier.reset();
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    pub(crate) fn reset_for_discontinuity(
        &mut self,
        semantic_state: &mut OrbitalSemanticStateInstance,
        reason: &str,
    ) {
        *semantic_state.subject_mut() = OrbitalClassificationSubject::Universe;
        *semantic_state.state_mut() = OrbitalClassification::GravitationalTrajectory;
        self.active_model = ActiveModel::SoftenedNBody;
        self.classifier.reset();
        self.diagnostics.perturbation_ratio = None;
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }
}

fn ensure_transition_coherence(
    coordinator: &OrbitalCoordinator,
    semantic_state: &OrbitalSemanticStateInstance,
) -> Result<(), PocTransitionError> {
    if coordinator.is_coherent_with(semantic_state) {
        Ok(())
    } else {
        Err(PocTransitionError::InvalidCoordinatorState(
            TransitionStateError::InconsistentSemanticState,
        ))
    }
}

fn differential_perturbation_ratio(
    pair: OrbitPair,
    masses: &[PointMassBody],
    source_procedures: &[MassContribution],
    gravitational_constant: f64,
    baseline_acceleration: crate::math::Vec3,
    gravity_kernel: &mut GravityKernel,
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
    let (Some(first_mass), Some(second_mass)) = (first.state().mass(), second.state().mass())
    else {
        return f64::INFINITY;
    };
    let reference = gravitational_constant * (first_mass + second_mass) / separation.powi(2);
    if !reference.is_finite() || reference <= f64::MIN_POSITIVE {
        return f64::INFINITY;
    }
    let external_sources = source_procedures
        .iter()
        .filter(|procedure| procedure.identity != pair.first && procedure.identity != pair.second)
        .cloned()
        .collect::<Vec<_>>();
    let external_field = match gravity_kernel.unsoftened_procedure_field(
        &external_sources,
        gravitational_constant,
        baseline_acceleration,
    ) {
        Ok(field) => field,
        Err(_) => return f64::INFINITY,
    };
    let first_acceleration = external_field
        .sample(&first.state().position)
        .and_then(|sample| sample.ok_or(GravityError::MissingMassSample));
    let second_acceleration = external_field
        .sample(&second.state().position)
        .and_then(|sample| sample.ok_or(GravityError::MissingMassSample));
    let (Ok(first_acceleration), Ok(second_acceleration)) =
        (first_acceleration, second_acceleration)
    else {
        return f64::INFINITY;
    };
    second_acceleration.subtract(first_acceleration).magnitude() / reference
}
