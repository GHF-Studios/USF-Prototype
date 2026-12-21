//! POC-owned recognition and stepping for isolated elliptic two-body motion.

use crate::{
    gravity::{step_masses, GravitySettings, PointMass, Vec3},
    orbit::{self, OrbitPair, OrbitalElements},
};
use usf::runtime::InspectableValue;

const ENTRY_TICKS: u8 = 3;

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

/// POC recognition/stepping behavior and its private entry hysteresis.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalClassifier {
    pub state: OrbitalSemanticState,
    pub diagnostics: OrbitalDiagnostics,
    pub provenance: OrbitalProvenance,
    entry_evidence: u8,
}

impl OrbitalClassifier {
    pub fn new() -> Self {
        Self {
            state: OrbitalSemanticState {
                active_model: ActiveModel::SoftenedNBody,
                pair: None,
                elements: None,
                barycenter: Vec3([0.0; 3]),
                barycenter_velocity: Vec3([0.0; 3]),
            },
            diagnostics: OrbitalDiagnostics {
                perturbation_ratio: 0.0,
                reason: "Waiting for stable two-body elliptic motion".into(),
            },
            provenance: OrbitalProvenance {
                simulation_time: 0.0,
                segment_id: 0,
            },
            entry_evidence: 0,
        }
    }

    pub fn model_label(&self) -> &'static str {
        match self.state.active_model {
            ActiveModel::SoftenedNBody => "softened-n-body",
            ActiveModel::KeplerTwoBody => "kepler-two-body",
        }
    }

    /// Advance exactly one authoritative model and report whether its regime
    /// changed. Candidate elements are always derived from the latest state at
    /// the tick boundary immediately before a handoff.
    pub fn step(
        &mut self,
        masses: &[PointMass],
        settings: GravitySettings,
    ) -> Result<Vec<PointMass>, String> {
        let next = match self.state.active_model {
            ActiveModel::SoftenedNBody => {
                step_masses(masses, settings).map_err(|error| format!("{error:?}"))?
            }
            ActiveModel::KeplerTwoBody => {
                let pair = self
                    .state
                    .pair
                    .ok_or_else(|| "active orbit has no pair".to_string())?;
                if masses.len() != 2 {
                    // The full N-body step is the ready replacement. Compute it
                    // before changing the active model so a failed candidate
                    // leaves the currently visible orbit untouched.
                    let next =
                        step_masses(masses, settings).map_err(|error| format!("{error:?}"))?;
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
                let elements = self
                    .state
                    .elements
                    .ok_or_else(|| "active orbit has no elements".to_string())?;
                let propagated = orbit::pair_state_at(
                    pair,
                    masses,
                    elements,
                    self.state.barycenter,
                    self.state.barycenter_velocity,
                    settings.gravitational_constant,
                    settings.dt,
                )
                .map_err(|error| format!("{error:?}"))?;
                self.state.barycenter = self
                    .state
                    .barycenter
                    .add(self.state.barycenter_velocity.scale(settings.dt));
                self.state.elements = Some(OrbitalElements {
                    mean_anomaly: (elements.mean_anomaly
                        + orbital_mean_motion(elements, masses, settings.gravitational_constant)
                            * settings.dt)
                        .rem_euclid(std::f64::consts::TAU),
                    ..elements
                });
                propagated.to_vec()
            }
        };

        self.provenance.simulation_time += settings.dt;
        if self.state.active_model == ActiveModel::SoftenedNBody {
            if masses.len() == 2 {
                let pair = OrbitPair::new(next[0].phenomenon, next[1].phenomenon)
                    .map_err(|error| format!("{error:?}"))?;
                match orbit::elements_from_state(pair, &next, settings.gravitational_constant) {
                    Ok((elements, center, center_velocity)) => {
                        self.entry_evidence = self.entry_evidence.saturating_add(1);
                        self.diagnostics.perturbation_ratio = 0.0;
                        self.diagnostics.reason = "Elliptic two-body motion recognized".into();
                        if self.entry_evidence >= ENTRY_TICKS {
                            // Re-derived from `next` on this committing tick.
                            self.state.active_model = ActiveModel::KeplerTwoBody;
                            self.state.pair = Some(pair);
                            self.state.elements = Some(elements);
                            self.state.barycenter = center;
                            self.state.barycenter_velocity = center_velocity;
                            self.provenance.segment_id =
                                self.provenance.segment_id.saturating_add(1);
                        }
                    }
                    Err(error) => {
                        self.entry_evidence = 0;
                        self.diagnostics.reason = format!("Trajectory mode: {error:?}");
                    }
                }
            } else {
                self.entry_evidence = 0;
                self.diagnostics.reason =
                    "Trajectory mode: orbital pairing is not defined for three or more Phenomena"
                        .into();
            }
        }
        Ok(next)
    }

    pub fn apply_elements(
        &mut self,
        masses: &[PointMass],
        settings: GravitySettings,
        elements: OrbitalElements,
    ) -> Result<Vec<PointMass>, String> {
        if self.state.active_model != ActiveModel::KeplerTwoBody {
            return Err(
                "orbital parameters are editable only while a valid orbit is active".into(),
            );
        }
        if !elements.is_valid() {
            return Err("orbital elements are outside the supported finite elliptic domain".into());
        }
        let pair = self
            .state
            .pair
            .ok_or_else(|| "active orbit has no pair".to_string())?;
        let next = orbit::pair_state_at(
            pair,
            masses,
            elements,
            self.state.barycenter,
            self.state.barycenter_velocity,
            settings.gravitational_constant,
            0.0,
        )
        .map_err(|error| format!("{error:?}"))?;
        self.state.elements = Some(elements);
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
        self.diagnostics.reason = "Orbital elements edited; current state updated".into();
        Ok(next.to_vec())
    }

    fn leave_orbit(&mut self, reason: &str) {
        self.state.active_model = ActiveModel::SoftenedNBody;
        self.state.pair = None;
        self.state.elements = None;
        self.entry_evidence = 0;
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    pub fn reset_for_discontinuity(&mut self, reason: &str) {
        self.state.active_model = ActiveModel::SoftenedNBody;
        self.state.pair = None;
        self.state.elements = None;
        self.entry_evidence = 0;
        self.diagnostics.perturbation_ratio = 0.0;
        self.diagnostics.reason = reason.into();
        self.provenance.segment_id = self.provenance.segment_id.saturating_add(1);
    }

    pub fn note_external_bodies_added(
        &mut self,
        masses: &[PointMass],
        gravitational_constant: f64,
    ) {
        if let Some(pair) = self.state.pair {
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
    use crate::{gravity::initial_masses, phenomena::PhenomenonId};

    #[test]
    fn semantic_state_is_distinct_from_classifier_evidence_diagnostics_and_provenance() {
        let mut classifier = OrbitalClassifier::new();
        let mut masses = initial_masses();
        let settings = GravitySettings::default();
        let trajectory = OrbitalSemanticState {
            active_model: ActiveModel::SoftenedNBody,
            pair: None,
            elements: None,
            barycenter: Vec3([0.0; 3]),
            barycenter_velocity: Vec3([0.0; 3]),
        };
        assert_eq!(classifier.state, trajectory);
        for evidence in 1..ENTRY_TICKS {
            masses = classifier.step(&masses, settings).unwrap();
            assert_eq!(classifier.state, trajectory);
            assert_eq!(classifier.entry_evidence, evidence);
            assert!(classifier.diagnostics.reason.contains("recognized"));
        }
        masses = classifier.step(&masses, settings).unwrap();
        assert_eq!(classifier.state.active_model, ActiveModel::KeplerTwoBody);
        assert!(classifier.state.pair.is_some());
        assert!(classifier.state.elements.is_some());
        assert_eq!(classifier.provenance.segment_id, 1);
        assert_eq!(
            classifier.provenance.simulation_time,
            settings.dt * f64::from(ENTRY_TICKS)
        );
        let before_invalid_step = classifier.clone();
        let invalid = GravitySettings {
            dt: f64::NAN,
            ..settings
        };
        assert!(classifier.step(&masses, invalid).is_err());
        assert_eq!(classifier, before_invalid_step);
        classifier.reset_for_discontinuity("edited");
        assert_eq!(classifier.state.active_model, ActiveModel::SoftenedNBody);
        assert!(classifier.state.pair.is_none());
        assert!(classifier.state.elements.is_none());
        assert_eq!(classifier.entry_evidence, 0);
        assert_eq!(classifier.diagnostics.reason, "edited");
        assert_eq!(classifier.provenance.segment_id, 2);
    }

    #[test]
    fn third_body_handoff_uses_full_n_body_candidate_on_next_tick() {
        let settings = GravitySettings::default();
        let mut semantics = OrbitalClassifier::new();
        let mut masses = initial_masses();
        for _ in 0..4 {
            masses = semantics.step(&masses, settings).unwrap();
        }
        assert_eq!(semantics.state.active_model, ActiveModel::KeplerTwoBody);
        masses.push(PointMass {
            phenomenon: PhenomenonId::new(3),
            mass: 1.0,
            position: Vec3([0.0, 0.1, 0.0]),
            velocity: Vec3([0.0; 3]),
        });
        semantics.note_external_bodies_added(&masses, settings.gravitational_constant);
        assert_eq!(semantics.state.active_model, ActiveModel::SoftenedNBody);
        assert!(semantics.diagnostics.reason.contains("external Phenomena"));
        let expected = step_masses(&masses, settings).unwrap();
        let first = semantics.step(&masses, settings).unwrap();
        assert_eq!(semantics.state.active_model, ActiveModel::SoftenedNBody);
        assert_eq!(first, expected);
        assert!(semantics.diagnostics.perturbation_ratio.is_finite());
        assert_eq!(semantics.provenance.segment_id, 2);
        let following = semantics.step(&first, settings).unwrap();
        assert_eq!(semantics.state.active_model, ActiveModel::SoftenedNBody);
        assert_eq!(following.len(), 3);
    }

    #[test]
    fn radial_fall_remains_in_trajectory_mode_with_a_reason() {
        let settings = GravitySettings::default();
        let mut semantics = OrbitalClassifier::new();
        let mut masses = crate::gravity::radial_fall_masses();
        for _ in 0..8 {
            masses = semantics.step(&masses, settings).unwrap();
        }
        assert_eq!(semantics.state.active_model, ActiveModel::SoftenedNBody);
        assert!(
            semantics.diagnostics.reason.contains("RadialDegeneracy")
                || semantics.diagnostics.reason.contains("UnsupportedConic")
        );
    }
}

pub fn orbital_semantics_value(semantic: &OrbitalClassifier) -> InspectableValue {
    let elements = semantic
        .state
        .elements
        .map(|elements| InspectableValue::Record {
            type_name: "OrbitalElements".into(),
            fields: vec![
                (
                    "semi_major_axis".into(),
                    InspectableValue::Scalar(elements.semi_major_axis),
                ),
                (
                    "eccentricity".into(),
                    InspectableValue::Scalar(elements.eccentricity),
                ),
                (
                    "inclination".into(),
                    InspectableValue::Scalar(elements.inclination),
                ),
                (
                    "longitude_ascending_node".into(),
                    InspectableValue::Scalar(elements.longitude_ascending_node),
                ),
                (
                    "argument_periapsis".into(),
                    InspectableValue::Scalar(elements.argument_periapsis),
                ),
                (
                    "mean_anomaly".into(),
                    InspectableValue::Scalar(elements.mean_anomaly),
                ),
            ],
        })
        .unwrap_or_else(|| InspectableValue::Record {
            type_name: "OrbitalElements".into(),
            fields: Vec::new(),
        });
    let angle_conventions = semantic
        .state
        .elements
        .map(|elements| {
            let equatorial = elements.inclination.sin().abs() <= 1.0e-8;
            let circular = elements.eccentricity <= 1.0e-8;
            InspectableValue::Record {
                type_name: "OrbitalAngleStatus".into(),
                fields: vec![
                    (
                        "inclination".into(),
                        InspectableValue::Text("defined".into()),
                    ),
                    (
                        "longitude_ascending_node".into(),
                        InspectableValue::Text(
                            if equatorial {
                                "conventional zero"
                            } else {
                                "defined"
                            }
                            .into(),
                        ),
                    ),
                    (
                        "argument_periapsis".into(),
                        InspectableValue::Text(
                            if circular {
                                "conventional zero for circular orbit"
                            } else if equatorial {
                                "longitude of periapsis convention"
                            } else {
                                "defined"
                            }
                            .into(),
                        ),
                    ),
                    (
                        "mean_anomaly".into(),
                        InspectableValue::Text(
                            if circular {
                                "circular longitude convention"
                            } else {
                                "defined"
                            }
                            .into(),
                        ),
                    ),
                ],
            }
        })
        .unwrap_or_else(|| InspectableValue::Record {
            type_name: "OrbitalAngleStatus".into(),
            fields: Vec::new(),
        });
    InspectableValue::Record {
        type_name: "OrbitalClassifier".into(),
        fields: vec![
            (
                "active_model".into(),
                InspectableValue::Text(semantic.model_label().into()),
            ),
            (
                "classification".into(),
                InspectableValue::Text(
                    if semantic.state.elements.is_some() {
                        "elliptic-binary"
                    } else {
                        "trajectory"
                    }
                    .into(),
                ),
            ),
            (
                "reason".into(),
                InspectableValue::Text(semantic.diagnostics.reason.clone()),
            ),
            (
                "pair".into(),
                InspectableValue::Sequence(
                    semantic
                        .state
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
            (
                "perturbation_ratio".into(),
                InspectableValue::Scalar(semantic.diagnostics.perturbation_ratio),
            ),
            (
                "simulation_time".into(),
                InspectableValue::Scalar(semantic.provenance.simulation_time),
            ),
            (
                "barycenter".into(),
                InspectableValue::Vector(semantic.state.barycenter.0.to_vec()),
            ),
            ("elements".into(), elements),
            ("angle_conventions".into(), angle_conventions),
        ],
    }
}

fn orbital_mean_motion(
    elements: OrbitalElements,
    masses: &[PointMass],
    gravitational_constant: f64,
) -> f64 {
    let total_mass: f64 = masses.iter().map(|body| body.mass).sum();
    (gravitational_constant * total_mass / elements.semi_major_axis.powi(3)).sqrt()
}
