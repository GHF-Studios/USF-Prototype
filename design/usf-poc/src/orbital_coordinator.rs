//! POC integration of classification with competing evolution models.

use crate::{
    gravity::{GravitySettings, PointMass, Vec3},
    orbit::{OrbitPair, OrbitalElements},
    orbital_evolution::{self, KeplerState},
    transition_error::{OrbitalTransitionError, TransitionStateError},
};

use super::{
    semantics::{
        initial_orbital_semantic_state, ActiveModel, OrbitalDiagnostics, OrbitalProvenance,
        OrbitalSemanticStateInstance,
    },
    EllipticPairClassification, OrbitalClassifier,
};

/// POC integration coordinator joining classification, model selection, and
/// candidate evolution at the state-transition boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalCoordinator {
    pub classifier: OrbitalClassifier,
    pub state: OrbitalSemanticStateInstance,
    pub diagnostics: OrbitalDiagnostics,
    pub provenance: OrbitalProvenance,
}

/// A complete POC transition candidate. The caller publishes its physical and
/// semantic state together only after preparation succeeds.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedOrbitalStep {
    pub masses: Vec<PointMass>,
    pub coordinator: OrbitalCoordinator,
}

impl OrbitalCoordinator {
    pub fn new() -> Self {
        Self {
            classifier: OrbitalClassifier::default(),
            state: initial_orbital_semantic_state(),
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

    pub fn model_label(&self) -> &'static str {
        match self.state.state().active_model {
            ActiveModel::SoftenedNBody => "softened-n-body",
            ActiveModel::KeplerTwoBody => "kepler-two-body",
        }
    }

    /// Prepare one physical and semantic transition without changing this
    /// coordinator. The caller owns the publication decision.
    pub fn prepare_step(
        &self,
        masses: &[PointMass],
        sources: &[PointMass],
        settings: GravitySettings,
    ) -> Result<PreparedOrbitalStep, OrbitalTransitionError> {
        let mut coordinator = self.clone();
        let masses = coordinator.advance(masses, sources, settings)?;
        Ok(PreparedOrbitalStep {
            masses,
            coordinator,
        })
    }

    /// Candidate elements are derived from the latest state immediately before
    /// a handoff. This mutates only the private candidate in `prepare_step`.
    fn advance(
        &mut self,
        masses: &[PointMass],
        sources: &[PointMass],
        settings: GravitySettings,
    ) -> Result<Vec<PointMass>, OrbitalTransitionError> {
        let next = match self.state.state().active_model {
            ActiveModel::SoftenedNBody => {
                orbital_evolution::advance_n_body(masses, sources, settings)?
            }
            ActiveModel::KeplerTwoBody => {
                let pair = self.state.state().pair.ok_or(
                    OrbitalTransitionError::InvalidCoordinatorState(
                        TransitionStateError::NoActivePair,
                    ),
                )?;
                if !is_pair_sources(pair, masses) || !is_pair_sources(pair, sources) {
                    // The full N-body step is the ready replacement. Compute it
                    // before changing the active model so a failed candidate
                    // leaves the currently visible orbit untouched.
                    let next = orbital_evolution::advance_n_body(masses, sources, settings)?;
                    let ratio = differential_perturbation_ratio(
                        pair,
                        sources,
                        settings.gravitational_constant,
                    );
                    self.diagnostics.perturbation_ratio = ratio;
                    self.leave_orbit(
                        "external Phenomena require full N-body trajectories; differential influence recorded",
                    );
                    self.provenance.simulation_time += settings.dt;
                    return Ok(next);
                }
                let elements = self.state.state().elements.ok_or(
                    OrbitalTransitionError::InvalidCoordinatorState(
                        TransitionStateError::NoActiveElements,
                    ),
                )?;
                let (next, evolved) = orbital_evolution::advance_kepler(
                    KeplerState {
                        pair,
                        elements,
                        barycenter: self.state.state().barycenter,
                        barycenter_velocity: self.state.state().barycenter_velocity,
                    },
                    masses,
                    settings,
                )?;
                self.state.state_mut().barycenter = evolved.barycenter;
                self.state.state_mut().elements = Some(evolved.elements);
                next
            }
        };

        self.provenance.simulation_time += settings.dt;
        if self.state.state().active_model == ActiveModel::SoftenedNBody {
            let observation = if exact_two_body_sources(&next, sources) {
                self.classifier
                    .observe(&next, settings.gravitational_constant)
            } else {
                self.classifier.reset();
                crate::orbital_classifier::ClassificationObservation {
                    candidate: None,
                    entry_ready: false,
                    evidence_ticks: 0,
                    reason:
                        "Trajectory mode: the mass Field is not an isolated two-body source set"
                            .into(),
                }
            };
            self.diagnostics.perturbation_ratio = 0.0;
            self.diagnostics.reason = observation.reason;
            if observation.entry_ready {
                if let Some(classification) = observation.candidate {
                    self.enter_orbit(classification);
                }
            }
        }
        Ok(next)
    }

    pub fn prepare_element_edit(
        &self,
        masses: &[PointMass],
        sources: &[PointMass],
        settings: GravitySettings,
        elements: OrbitalElements,
    ) -> Result<PreparedOrbitalStep, OrbitalTransitionError> {
        let mut coordinator = self.clone();
        if self.state.state().active_model != ActiveModel::KeplerTwoBody {
            return Err(OrbitalTransitionError::InvalidCoordinatorState(
                TransitionStateError::ElementEditRequiresActiveOrbit,
            ));
        }
        let pair =
            self.state
                .state()
                .pair
                .ok_or(OrbitalTransitionError::InvalidCoordinatorState(
                    TransitionStateError::NoActivePair,
                ))?;
        if !is_pair_sources(pair, masses) || !is_pair_sources(pair, sources) {
            return Err(OrbitalTransitionError::InvalidCoordinatorState(
                TransitionStateError::NoActivePair,
            ));
        }
        let current_elements =
            self.state
                .state()
                .elements
                .ok_or(OrbitalTransitionError::InvalidCoordinatorState(
                    TransitionStateError::NoActiveElements,
                ))?;
        let next = orbital_evolution::apply_elements(
            KeplerState {
                pair,
                elements: current_elements,
                barycenter: self.state.state().barycenter,
                barycenter_velocity: self.state.state().barycenter_velocity,
            },
            masses,
            settings.gravitational_constant,
            elements,
        )?;
        coordinator.state.state_mut().elements = Some(elements);
        coordinator.provenance.segment_id = coordinator.provenance.segment_id.saturating_add(1);
        coordinator.diagnostics.reason = "Orbital elements edited; current state updated".into();
        Ok(PreparedOrbitalStep {
            masses: next,
            coordinator,
        })
    }

    fn enter_orbit(&mut self, classification: EllipticPairClassification) {
        let state = self.state.state_mut();
        state.active_model = ActiveModel::KeplerTwoBody;
        state.pair = Some(classification.pair);
        state.elements = Some(classification.elements);
        state.barycenter = classification.barycenter;
        state.barycenter_velocity = classification.barycenter_velocity;
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    fn leave_orbit(&mut self, reason: &str) {
        let state = self.state.state_mut();
        state.active_model = ActiveModel::SoftenedNBody;
        state.pair = None;
        state.elements = None;
        self.classifier.reset();
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    pub fn reset_for_discontinuity(&mut self, reason: &str) {
        let state = self.state.state_mut();
        state.active_model = ActiveModel::SoftenedNBody;
        state.pair = None;
        state.elements = None;
        self.classifier.reset();
        self.diagnostics.perturbation_ratio = 0.0;
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    pub fn note_external_bodies_added(
        &mut self,
        masses: &[PointMass],
        gravitational_constant: f64,
    ) {
        if let Some(pair) = self.state.state().pair {
            self.diagnostics.perturbation_ratio =
                differential_perturbation_ratio(pair, masses, gravitational_constant);
        }
        self.leave_orbit(
            "external Phenomena require full N-body trajectories; differential influence recorded",
        );
    }
}

fn is_pair_sources(pair: OrbitPair, sources: &[PointMass]) -> bool {
    sources.len() == 2
        && sources.iter().any(|body| body.phenomenon == pair.first)
        && sources.iter().any(|body| body.phenomenon == pair.second)
}

fn exact_two_body_sources(masses: &[PointMass], sources: &[PointMass]) -> bool {
    masses.len() == 2
        && sources.len() == 2
        && masses.iter().all(|body| {
            sources
                .iter()
                .any(|source| source.phenomenon == body.phenomenon)
        })
}

fn differential_perturbation_ratio(
    pair: OrbitPair,
    masses: &[PointMass],
    gravitational_constant: f64,
) -> f64 {
    let Some(first) = masses.iter().find(|body| body.phenomenon == pair.first) else {
        return f64::INFINITY;
    };
    let Some(second) = masses.iter().find(|body| body.phenomenon == pair.second) else {
        return f64::INFINITY;
    };
    let separation = second.position.subtract(first.position).magnitude();
    let reference = gravitational_constant * (first.mass + second.mass) / separation.powi(2);
    if !reference.is_finite() || reference <= f64::MIN_POSITIVE {
        return f64::INFINITY;
    }
    let mut differential = Vec3([0.0; 3]);
    for source in masses
        .iter()
        .filter(|body| body.phenomenon != pair.first && body.phenomenon != pair.second)
    {
        let a = unsoftened_acceleration(source, first.position, gravitational_constant);
        let b = unsoftened_acceleration(source, second.position, gravitational_constant);
        if !a.is_finite() || !b.is_finite() {
            return f64::INFINITY;
        }
        differential = differential.add(b.subtract(a));
    }
    differential.magnitude() / reference
}

fn unsoftened_acceleration(source: &PointMass, at: Vec3, gravitational_constant: f64) -> Vec3 {
    let displacement = source.position.subtract(at);
    let distance_squared = displacement.squared_length();
    if distance_squared <= 1.0e-24 {
        return Vec3([f64::INFINITY; 3]);
    }
    displacement.scale(gravitational_constant * source.mass / distance_squared.powf(1.5))
}
