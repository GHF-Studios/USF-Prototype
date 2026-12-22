//! POC orbital semantic state and model-transition integration.

use crate::{
    gravity::{GravitySettings, PointMass, Vec3},
    orbit::{OrbitPair, OrbitalElements},
    orbital_evolution::{self, KeplerState},
    transition_error::{OrbitalTransitionError, TransitionStateError},
};
use usf::semantic_state::{SemanticState, SemanticStateId};
use usf_runtime_api::InspectableValue;

pub(crate) const ORBITAL_STATE_DEFINITION_ID: &str = "orbital-semantics";
pub(crate) const ORBITAL_STATE_INSTANCE_ID: &str = "orbital-state/primary";

pub(crate) const ACTIVE_MODEL_PROPERTY_ID: &str = "active_model";
pub(crate) const PAIR_PROPERTY_ID: &str = "pair";
pub(crate) const ELEMENTS_PROPERTY_ID: &str = "elements";
pub(crate) const BARYCENTER_PROPERTY_ID: &str = "barycenter";
pub(crate) const BARYCENTER_VELOCITY_PROPERTY_ID: &str = "barycenter_velocity";
pub(crate) const SEMI_MAJOR_AXIS_PROPERTY_ID: &str = "semi_major_axis";
pub(crate) const ECCENTRICITY_PROPERTY_ID: &str = "eccentricity";
pub(crate) const INCLINATION_PROPERTY_ID: &str = "inclination";
pub(crate) const LONGITUDE_ASCENDING_NODE_PROPERTY_ID: &str = "longitude_ascending_node";
pub(crate) const ARGUMENT_PERIAPSIS_PROPERTY_ID: &str = "argument_periapsis";
pub(crate) const MEAN_ANOMALY_PROPERTY_ID: &str = "mean_anomaly";

pub use crate::orbital_classifier::{
    ClassificationObservation, EllipticPairClassification, OrbitalClassifier,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveModel {
    SoftenedNBody,
    KeplerTwoBody,
}
/// Derived current-run POC classification and values used by the active model.
/// This does not establish a general authority or persistence policy.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalSemanticState {
    pub active_model: ActiveModel,
    pub pair: Option<OrbitPair>,
    pub elements: Option<OrbitalElements>,
    pub barycenter: Vec3,
    pub barycenter_velocity: Vec3,
}

/// Core identity paired with this POC's content-defined semantic value.
pub type OrbitalSemanticStateInstance = SemanticState<OrbitalSemanticState>;

/// Recognition diagnostics, separate from the classification used to evolve motion.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalDiagnostics {
    pub perturbation_ratio: f64,
    pub reason: String,
}

/// Time and trajectory provenance for this runtime instance.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalProvenance {
    pub simulation_time: f64,
    pub segment_id: u64,
}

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
            state: OrbitalSemanticStateInstance::new(
                SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
                OrbitalSemanticState {
                    active_model: ActiveModel::SoftenedNBody,
                    pair: None,
                    elements: None,
                    barycenter: Vec3([0.0; 3]),
                    barycenter_velocity: Vec3([0.0; 3]),
                },
            ),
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
        settings: GravitySettings,
    ) -> Result<PreparedOrbitalStep, OrbitalTransitionError> {
        let mut coordinator = self.clone();
        let masses = coordinator.advance(masses, settings)?;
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
        settings: GravitySettings,
    ) -> Result<Vec<PointMass>, OrbitalTransitionError> {
        let next = match self.state.state().active_model {
            ActiveModel::SoftenedNBody => orbital_evolution::advance_n_body(masses, settings)?,
            ActiveModel::KeplerTwoBody => {
                let pair = self.state.state().pair.ok_or(
                    OrbitalTransitionError::InvalidCoordinatorState(
                        TransitionStateError::NoActivePair,
                    ),
                )?;
                if masses.len() != 2 {
                    // The full N-body step is the ready replacement. Compute it
                    // before changing the active model so a failed candidate
                    // leaves the currently visible orbit untouched.
                    let next = orbital_evolution::advance_n_body(masses, settings)?;
                    let ratio = differential_perturbation_ratio(
                        pair,
                        masses,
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
            let observation = self
                .classifier
                .observe(&next, settings.gravitational_constant);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        gravity::{initial_masses, step_masses, GravityError},
        orbital_classifier::ENTRY_TICKS,
        phenomena::PhenomenonId,
        transition_error::OrbitalTransitionError,
    };

    #[test]
    fn semantic_state_is_distinct_from_classifier_evidence_diagnostics_and_provenance() {
        let mut classifier = OrbitalCoordinator::new();
        let mut masses = initial_masses();
        let settings = GravitySettings::default();
        let invalid = GravitySettings {
            dt: f64::NAN,
            ..settings
        };
        assert_eq!(
            classifier.prepare_step(&masses, invalid).unwrap_err(),
            OrbitalTransitionError::Gravity(GravityError::InvalidSettings)
        );
        let trajectory = OrbitalSemanticStateInstance::new(
            SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
            OrbitalSemanticState {
                active_model: ActiveModel::SoftenedNBody,
                pair: None,
                elements: None,
                barycenter: Vec3([0.0; 3]),
                barycenter_velocity: Vec3([0.0; 3]),
            },
        );
        assert_eq!(classifier.state, trajectory);
        for evidence in 1..ENTRY_TICKS {
            let authoritative = classifier.clone();
            let prepared = classifier.prepare_step(&masses, settings).unwrap();
            assert_eq!(
                classifier, authoritative,
                "preparing a transition must not mutate authoritative semantic state"
            );
            masses = prepared.masses;
            classifier = prepared.coordinator;
            assert_eq!(classifier.state, trajectory);
            assert_eq!(classifier.classifier.evidence_ticks(), evidence);
            assert!(classifier.diagnostics.reason.contains("recognized"));
        }
        let prepared = classifier.prepare_step(&masses, settings).unwrap();
        masses = prepared.masses;
        classifier = prepared.coordinator;
        assert_eq!(
            classifier.state.state().active_model,
            ActiveModel::KeplerTwoBody
        );
        assert_eq!(
            classifier.state.id().as_str(),
            ORBITAL_STATE_INSTANCE_ID,
            "classification changes the semantic value without changing instance identity"
        );
        assert!(classifier.state.state().pair.is_some());
        assert!(classifier.state.state().elements.is_some());
        assert_eq!(classifier.provenance.segment_id, 1);
        assert_eq!(
            classifier.provenance.simulation_time,
            settings.dt * f64::from(ENTRY_TICKS)
        );
        let before_invalid_step = classifier.clone();
        assert_eq!(
            classifier.prepare_step(&masses, invalid).unwrap_err(),
            OrbitalTransitionError::Orbit(crate::orbit::OrbitError::InvalidInput)
        );
        assert_eq!(classifier, before_invalid_step);
        classifier.reset_for_discontinuity("edited");
        assert_eq!(
            classifier.state.state().active_model,
            ActiveModel::SoftenedNBody
        );
        assert_eq!(classifier.state.id().as_str(), ORBITAL_STATE_INSTANCE_ID);
        assert!(classifier.state.state().pair.is_none());
        assert!(classifier.state.state().elements.is_none());
        assert_eq!(classifier.classifier.evidence_ticks(), 0);
        assert_eq!(classifier.diagnostics.reason, "edited");
        assert_eq!(classifier.provenance.segment_id, 2);
    }

    #[test]
    fn third_body_handoff_uses_full_n_body_candidate_on_next_tick() {
        let settings = GravitySettings::default();
        let mut semantics = OrbitalCoordinator::new();
        let mut masses = initial_masses();
        for _ in 0..4 {
            let prepared = semantics.prepare_step(&masses, settings).unwrap();
            masses = prepared.masses;
            semantics = prepared.coordinator;
        }
        assert_eq!(
            semantics.state.state().active_model,
            ActiveModel::KeplerTwoBody
        );
        masses.push(PointMass {
            phenomenon: PhenomenonId::new(3),
            mass: 1.0,
            position: Vec3([0.0, 0.1, 0.0]),
            velocity: Vec3([0.0; 3]),
        });
        semantics.note_external_bodies_added(&masses, settings.gravitational_constant);
        assert_eq!(
            semantics.state.state().active_model,
            ActiveModel::SoftenedNBody
        );
        assert!(semantics.diagnostics.reason.contains("external Phenomena"));
        let expected = step_masses(&masses, settings).unwrap();
        let prepared = semantics.prepare_step(&masses, settings).unwrap();
        let first = prepared.masses;
        semantics = prepared.coordinator;
        assert_eq!(
            semantics.state.state().active_model,
            ActiveModel::SoftenedNBody
        );
        assert_eq!(first, expected);
        assert!(semantics.diagnostics.perturbation_ratio.is_finite());
        assert_eq!(semantics.provenance.segment_id, 2);
        let prepared = semantics.prepare_step(&first, settings).unwrap();
        let following = prepared.masses;
        semantics = prepared.coordinator;
        assert_eq!(
            semantics.state.state().active_model,
            ActiveModel::SoftenedNBody
        );
        assert_eq!(following.len(), 3);
    }

    #[test]
    fn radial_fall_remains_in_trajectory_mode_with_a_reason() {
        let settings = GravitySettings::default();
        let mut semantics = OrbitalCoordinator::new();
        let mut masses = crate::gravity::radial_fall_masses();
        for _ in 0..8 {
            let prepared = semantics.prepare_step(&masses, settings).unwrap();
            masses = prepared.masses;
            semantics = prepared.coordinator;
        }
        assert_eq!(
            semantics.state.state().active_model,
            ActiveModel::SoftenedNBody
        );
        assert!(
            semantics.diagnostics.reason.contains("RadialDegeneracy")
                || semantics.diagnostics.reason.contains("UnsupportedConic")
        );
    }
}

pub fn orbital_semantic_state_value(state: &OrbitalSemanticStateInstance) -> InspectableValue {
    let state = state.state();
    let elements = state
        .elements
        .map(|elements| InspectableValue::Record {
            type_name: "OrbitalElements".into(),
            fields: vec![
                (
                    SEMI_MAJOR_AXIS_PROPERTY_ID.into(),
                    InspectableValue::Scalar(elements.semi_major_axis),
                ),
                (
                    ECCENTRICITY_PROPERTY_ID.into(),
                    InspectableValue::Scalar(elements.eccentricity),
                ),
                (
                    INCLINATION_PROPERTY_ID.into(),
                    InspectableValue::Scalar(elements.inclination),
                ),
                (
                    LONGITUDE_ASCENDING_NODE_PROPERTY_ID.into(),
                    InspectableValue::Scalar(elements.longitude_ascending_node),
                ),
                (
                    ARGUMENT_PERIAPSIS_PROPERTY_ID.into(),
                    InspectableValue::Scalar(elements.argument_periapsis),
                ),
                (
                    MEAN_ANOMALY_PROPERTY_ID.into(),
                    InspectableValue::Scalar(elements.mean_anomaly),
                ),
            ],
        })
        .unwrap_or_else(|| InspectableValue::Record {
            type_name: "OrbitalElements".into(),
            fields: Vec::new(),
        });
    InspectableValue::Record {
        type_name: "OrbitalSemanticState".into(),
        fields: vec![
            (
                ACTIVE_MODEL_PROPERTY_ID.into(),
                InspectableValue::Text(
                    match state.active_model {
                        ActiveModel::SoftenedNBody => "softened-n-body",
                        ActiveModel::KeplerTwoBody => "kepler-two-body",
                    }
                    .into(),
                ),
            ),
            (
                PAIR_PROPERTY_ID.into(),
                InspectableValue::Sequence(
                    state
                        .pair
                        .map(|pair| {
                            vec![
                                InspectableValue::PhenomenonRef(pair.first),
                                InspectableValue::PhenomenonRef(pair.second),
                            ]
                        })
                        .unwrap_or_default(),
                ),
            ),
            (ELEMENTS_PROPERTY_ID.into(), elements),
            (
                BARYCENTER_PROPERTY_ID.into(),
                InspectableValue::Vector(state.barycenter.0.to_vec()),
            ),
            (
                BARYCENTER_VELOCITY_PROPERTY_ID.into(),
                InspectableValue::Vector(state.barycenter_velocity.0.to_vec()),
            ),
        ],
    }
}
