//! POC orbital recognition, independent of the model used to advance motion.

use crate::{
    math::Vec3,
    usf_content::{
        phenomena::point_mass::PointMassBody,
        semantic_states::orbit::{OrbitError, OrbitPair, OrbitalElements},
    },
};
use std::num::NonZeroU8;
use usf_core::definition::ClassifierDefinition;
use usf_core::{classifier::Classifier, field::FieldId};

/// POC-authored persistence requirement for accepting an elliptic-pair
/// classification. A nonzero value is required because a candidate must be
/// observed before the classification can be accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrbitalClassifierDefinition {
    required_consecutive_observations: NonZeroU8,
}

impl OrbitalClassifierDefinition {
    pub const fn new(required_consecutive_observations: NonZeroU8) -> Self {
        Self {
            required_consecutive_observations,
        }
    }

    pub const fn required_consecutive_observations(self) -> NonZeroU8 {
        self.required_consecutive_observations
    }
}

impl Default for OrbitalClassifierDefinition {
    fn default() -> Self {
        Self::new(NonZeroU8::new(3).expect("three is nonzero"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EllipticPairClassification {
    pub source_field: FieldId,
    pub pair: OrbitPair,
    pub elements: OrbitalElements,
    pub barycenter: Vec3,
    pub barycenter_velocity: Vec3,
}

/// A candidate and its persistence evidence, where neither count can be zero.
///
/// Keeping both values in one type means callers can distinguish an observed
/// candidate from one that has met this classifier's authored entry threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassificationEvidence {
    consecutive_observations: NonZeroU8,
    required_observations: NonZeroU8,
}

impl ClassificationEvidence {
    fn new(consecutive_observations: u8, required_observations: NonZeroU8) -> Self {
        Self {
            consecutive_observations: NonZeroU8::new(consecutive_observations)
                .expect("a candidate observation has positive evidence"),
            required_observations,
        }
    }

    pub const fn consecutive_observations(self) -> NonZeroU8 {
        self.consecutive_observations
    }

    pub const fn required_observations(self) -> NonZeroU8 {
        self.required_observations
    }

    pub const fn is_confirmed(self) -> bool {
        self.consecutive_observations.get() >= self.required_observations.get()
    }
}

/// Recognition output with impossible candidate/evidence combinations removed.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassificationObservation {
    NoCandidate {
        reason: String,
    },
    Candidate {
        classification: EllipticPairClassification,
        evidence: ClassificationEvidence,
    },
}

impl ClassificationObservation {
    pub fn reason(&self) -> &str {
        match self {
            Self::NoCandidate { reason } => reason,
            Self::Candidate { evidence, .. } if evidence.is_confirmed() => {
                "Elliptic two-body motion recognized"
            }
            Self::Candidate { .. } => "Elliptic two-body candidate awaiting persistence evidence",
        }
    }
}

/// The subset and model parameter consumed by orbital recognition.
pub struct OrbitalClassificationInputs<'a> {
    pub source_field: FieldId,
    pub masses: &'a [PointMassBody],
    pub gravitational_constant: f64,
}

/// Stateful recognition evidence. This type does not advance Phenomena or
/// choose which evolution model is authoritative.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrbitalClassifier {
    definition: OrbitalClassifierDefinition,
    entry_evidence: u8,
    entry_pair: Option<OrbitPair>,
    entry_field: Option<FieldId>,
}

/// Persistent evidence retained while one orbital candidate remains stable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassificationProgress {
    pub pair: Option<OrbitPair>,
    pub source_field: Option<FieldId>,
    pub consecutive_observations: u8,
    pub required_observations: u8,
}

impl OrbitalClassifier {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "orbital-classifier";
    /// Logical Field domain used to select its classified Phenomena.
    pub const INPUT_FIELD_IDS: &'static [&'static str] =
        &[crate::usf_content::fields::mass::MassField::DEFINITION_ID];
    /// Phenomenon types this classifier can currently inspect.
    pub const INPUT_PHENOMENON_TYPE_IDS: &'static [&'static str] =
        &[crate::usf_content::phenomena::point_mass::POINT_MASS_TYPE_ID];

    /// Rust-authored description of this stateful recognition mechanism.
    pub fn definition() -> ClassifierDefinition {
        ClassifierDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Orbital classifier".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Recognizes persistent, isolated elliptic two-body motion; it does not select or advance an evolution model.".into(),
            input_field_ids: Self::INPUT_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
            input_phenomenon_type_ids: Self::INPUT_PHENOMENON_TYPE_IDS
                .iter()
                .map(|id| (*id).into())
                .collect(),
            result_rust_type: std::any::type_name::<ClassificationObservation>().into(),
        }
    }

    pub fn new(definition: OrbitalClassifierDefinition) -> Self {
        Self {
            definition,
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        self.entry_evidence = 0;
        self.entry_pair = None;
        self.entry_field = None;
    }

    pub fn progress(&self) -> ClassificationProgress {
        ClassificationProgress {
            pair: (self.entry_evidence > 0)
                .then_some(self.entry_pair)
                .flatten(),
            source_field: (self.entry_evidence > 0)
                .then(|| self.entry_field.clone())
                .flatten(),
            consecutive_observations: self.entry_evidence,
            required_observations: self.definition.required_consecutive_observations().get(),
        }
    }
}

impl Classifier<OrbitalClassificationInputs<'_>> for OrbitalClassifier {
    type Output = ClassificationObservation;

    fn classify(&mut self, inputs: &OrbitalClassificationInputs<'_>) -> Self::Output {
        let masses = inputs.masses;
        let gravitational_constant = inputs.gravitational_constant;
        if masses.len() != 2 {
            self.entry_evidence = 0;
            return ClassificationObservation::NoCandidate {
                reason:
                    "Trajectory mode: orbital pairing is not defined for three or more Phenomena"
                        .into(),
            };
        }

        let pair = match OrbitPair::new(masses[0].id(), masses[1].id()) {
            Ok(pair) => pair,
            Err(error) => {
                self.entry_evidence = 0;
                return ClassificationObservation::NoCandidate {
                    reason: format!("Trajectory mode: {error:?}"),
                };
            }
        };

        let separation = masses[0]
            .state()
            .position
            .subtract(masses[1].state().position)
            .magnitude();
        let contact_distance = masses[0].state().radius + masses[1].state().radius;
        if !separation.is_finite() || separation <= contact_distance {
            self.entry_evidence = 0;
            return ClassificationObservation::NoCandidate {
                reason: "Trajectory mode: overlapping spheres are not an isolated Kepler pair"
                    .into(),
            };
        }

        // Evidence only accumulates for one stable candidate. A changing
        // source pair must establish its own three consecutive observations.
        if self.entry_pair != Some(pair) || self.entry_field.as_ref() != Some(&inputs.source_field)
        {
            self.entry_pair = Some(pair);
            self.entry_field = Some(inputs.source_field.clone());
            self.entry_evidence = 0;
        }

        match elements_from_state(pair, masses, gravitational_constant) {
            Ok((elements, barycenter, barycenter_velocity)) => {
                self.entry_evidence = self.entry_evidence.saturating_add(1);
                ClassificationObservation::Candidate {
                    classification: EllipticPairClassification {
                        pair,
                        source_field: inputs.source_field.clone(),
                        elements,
                        barycenter,
                        barycenter_velocity,
                    },
                    evidence: ClassificationEvidence::new(
                        self.entry_evidence,
                        self.definition.required_consecutive_observations(),
                    ),
                }
            }
            Err(error) => {
                self.entry_evidence = 0;
                ClassificationObservation::NoCandidate {
                    reason: format!("Trajectory mode: {error:?}"),
                }
            }
        }
    }
}

const EPSILON: f64 = 1.0e-10;

/// Classifier math: fit the instantaneous two-body state to elliptic elements.
fn elements_from_state(
    pair: OrbitPair,
    masses: &[PointMassBody],
    gravitational_constant: f64,
) -> Result<(OrbitalElements, Vec3, Vec3), OrbitError> {
    if !gravitational_constant.is_finite() || gravitational_constant <= 0.0 {
        return Err(OrbitError::InvalidInput);
    }
    let first = unique_member(masses, pair.first)?;
    let second = unique_member(masses, pair.second)?;
    let first_mass = first.state().mass().ok_or(OrbitError::InvalidInput)?;
    let second_mass = second.state().mass().ok_or(OrbitError::InvalidInput)?;
    let total_mass = first_mass + second_mass;
    if !first_mass.is_finite()
        || !second_mass.is_finite()
        || first_mass <= 0.0
        || second_mass <= 0.0
        || !total_mass.is_finite()
    {
        return Err(OrbitError::InvalidInput);
    }
    let mu = gravitational_constant * total_mass;
    let r = second.state().position.subtract(first.state().position);
    let v = second.state().velocity.subtract(first.state().velocity);
    let radius = r.magnitude();
    if !mu.is_finite() || mu <= 0.0 || !radius.is_finite() || radius <= EPSILON || !v.is_finite() {
        return Err(OrbitError::InvalidInput);
    }
    let h = cross(r, v);
    let h_len = h.magnitude();
    if !h_len.is_finite() || h_len <= EPSILON * radius.max(1.0) * v.magnitude().max(1.0) {
        return Err(OrbitError::RadialDegeneracy);
    }
    let e_vec = cross(v, h).scale(1.0 / mu).subtract(r.scale(1.0 / radius));
    let eccentricity = e_vec.magnitude();
    let specific_energy = 0.5 * v.squared_length() - mu / radius;
    let energy_scale = 0.5 * v.squared_length() + mu / radius;
    if !specific_energy.is_finite()
        || specific_energy >= -EPSILON * energy_scale
        || !eccentricity.is_finite()
        || eccentricity >= 1.0 - EPSILON
    {
        return Err(OrbitError::UnsupportedConic);
    }
    let semi_major_axis = -mu / (2.0 * specific_energy);
    let h_hat = h.scale(1.0 / h_len);
    let node = cross(Vec3([0.0, 0.0, 1.0]), h);
    let node_len = node.magnitude();
    let equatorial = node_len <= EPSILON * h_len;
    let circular = eccentricity <= 1.0e-8;
    let longitude_ascending_node = if equatorial {
        0.0
    } else {
        wrap(node.0[1].atan2(node.0[0]))
    };
    let argument_periapsis = if circular {
        0.0
    } else if equatorial {
        wrap(
            (if h_hat.0[2] < 0.0 {
                -e_vec.0[1]
            } else {
                e_vec.0[1]
            })
            .atan2(e_vec.0[0]),
        )
    } else {
        let cosine = dot(node, e_vec) / (node_len * eccentricity);
        let mut angle = cosine.clamp(-1.0, 1.0).acos();
        if e_vec.0[2] < 0.0 {
            angle = std::f64::consts::TAU - angle;
        }
        wrap(angle)
    };
    let true_anomaly = if circular {
        let basis = perifocal_basis(
            0.0,
            if equatorial {
                0.0
            } else {
                longitude_ascending_node
            },
            h_hat,
        );
        wrap(atan2_in_plane(r, basis.0, basis.1))
    } else {
        let cosine = dot(e_vec, r) / (eccentricity * radius);
        let mut angle = cosine.clamp(-1.0, 1.0).acos();
        if dot(r, v) < 0.0 {
            angle = std::f64::consts::TAU - angle;
        }
        wrap(angle)
    };
    let eccentric_anomaly = 2.0
        * (((1.0 - eccentricity).sqrt() * (true_anomaly / 2.0).sin())
            .atan2((1.0 + eccentricity).sqrt() * (true_anomaly / 2.0).cos()));
    let mean_anomaly = wrap(eccentric_anomaly - eccentricity * eccentric_anomaly.sin());
    let elements = OrbitalElements {
        semi_major_axis,
        eccentricity,
        inclination: h_hat.0[2].clamp(-1.0, 1.0).acos(),
        longitude_ascending_node,
        argument_periapsis,
        mean_anomaly,
    };
    if !elements.is_valid() {
        return Err(OrbitError::NumericalFailure);
    }
    let barycenter = first
        .state()
        .position
        .scale(first_mass / total_mass)
        .add(second.state().position.scale(second_mass / total_mass));
    let barycenter_velocity = first
        .state()
        .velocity
        .scale(first_mass / total_mass)
        .add(second.state().velocity.scale(second_mass / total_mass));
    if !barycenter.is_finite() || !barycenter_velocity.is_finite() {
        return Err(OrbitError::NumericalFailure);
    }
    Ok((elements, barycenter, barycenter_velocity))
}

fn unique_member(
    masses: &[PointMassBody],
    id: usf_core::phenomenon::PhenomenonId,
) -> Result<&PointMassBody, OrbitError> {
    let mut matching = masses.iter().filter(|mass| mass.id() == id);
    let member = matching.next().ok_or(OrbitError::MissingMember)?;
    if matching.next().is_some() {
        return Err(OrbitError::InvalidInput);
    }
    Ok(member)
}

fn wrap(angle: f64) -> f64 {
    angle.rem_euclid(std::f64::consts::TAU)
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3([
        a.0[1] * b.0[2] - a.0[2] * b.0[1],
        a.0[2] * b.0[0] - a.0[0] * b.0[2],
        a.0[0] * b.0[1] - a.0[1] * b.0[0],
    ])
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.0[0] * b.0[0] + a.0[1] * b.0[1] + a.0[2] * b.0[2]
}

fn perifocal_basis(node: f64, _inclination: f64, h_hat: Vec3) -> (Vec3, Vec3) {
    let (s, c) = node.sin_cos();
    let x = Vec3([c, s, 0.0]);
    (x, cross(h_hat, x))
}

fn atan2_in_plane(r: Vec3, x: Vec3, y: Vec3) -> f64 {
    dot(r, y).atan2(dot(r, x))
}
