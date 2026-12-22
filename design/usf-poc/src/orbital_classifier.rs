//! POC orbital recognition, independent of the model used to advance motion.

use crate::{
    gravity::PointMass,
    orbit::{self, OrbitPair, OrbitalElements},
};
use usf::{classifier::Classifier, field::FieldId};

pub(crate) const ENTRY_TICKS: u8 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct EllipticPairClassification {
    pub source_field: FieldId,
    pub pair: OrbitPair,
    pub elements: OrbitalElements,
    pub barycenter: crate::gravity::Vec3,
    pub barycenter_velocity: crate::gravity::Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClassificationObservation {
    pub candidate: Option<EllipticPairClassification>,
    pub entry_ready: bool,
    pub evidence_ticks: u8,
    pub reason: String,
}

/// The subset and model parameter consumed by orbital recognition.
pub struct OrbitalClassificationInputs<'a> {
    pub source_field: FieldId,
    pub masses: &'a [PointMass],
    pub gravitational_constant: f64,
}

/// Stateful recognition evidence. This type does not advance Phenomena or
/// choose which evolution model is authoritative.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrbitalClassifier {
    entry_evidence: u8,
    entry_pair: Option<OrbitPair>,
    entry_field: Option<FieldId>,
}

impl OrbitalClassifier {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "orbital-classifier";
    /// Logical Field domain used to select its classified Phenomena.
    pub const INPUT_FIELD_IDS: &'static [&'static str] =
        &[crate::fields::mass::MassField::DEFINITION_ID];
    /// Phenomenon types this classifier can currently inspect.
    pub const INPUT_PHENOMENON_TYPE_IDS: &'static [&'static str] =
        &[crate::phenomena::POINT_MASS_TYPE_ID];

    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.entry_evidence = 0;
        self.entry_pair = None;
        self.entry_field = None;
    }
}

impl Classifier<OrbitalClassificationInputs<'_>> for OrbitalClassifier {
    type Output = ClassificationObservation;

    fn classify(&mut self, inputs: &OrbitalClassificationInputs<'_>) -> Self::Output {
        let masses = inputs.masses;
        let gravitational_constant = inputs.gravitational_constant;
        if masses.len() != 2 {
            self.entry_evidence = 0;
            return ClassificationObservation {
                candidate: None,
                entry_ready: false,
                evidence_ticks: 0,
                reason:
                    "Trajectory mode: orbital pairing is not defined for three or more Phenomena"
                        .into(),
            };
        }

        let pair = match OrbitPair::new(masses[0].phenomenon, masses[1].phenomenon) {
            Ok(pair) => pair,
            Err(error) => {
                self.entry_evidence = 0;
                return ClassificationObservation {
                    candidate: None,
                    entry_ready: false,
                    evidence_ticks: 0,
                    reason: format!("Trajectory mode: {error:?}"),
                };
            }
        };

        // Evidence only accumulates for one stable candidate. A changing
        // source pair must establish its own three consecutive observations.
        if self.entry_pair != Some(pair) || self.entry_field.as_ref() != Some(&inputs.source_field)
        {
            self.entry_pair = Some(pair);
            self.entry_field = Some(inputs.source_field.clone());
            self.entry_evidence = 0;
        }

        match orbit::elements_from_state(pair, masses, gravitational_constant) {
            Ok((elements, barycenter, barycenter_velocity)) => {
                self.entry_evidence = self.entry_evidence.saturating_add(1);
                ClassificationObservation {
                    candidate: Some(EllipticPairClassification {
                        pair,
                        source_field: inputs.source_field.clone(),
                        elements,
                        barycenter,
                        barycenter_velocity,
                    }),
                    entry_ready: self.entry_evidence >= ENTRY_TICKS,
                    evidence_ticks: self.entry_evidence,
                    reason: "Elliptic two-body motion recognized".into(),
                }
            }
            Err(error) => {
                self.entry_evidence = 0;
                ClassificationObservation {
                    candidate: None,
                    entry_ready: false,
                    evidence_ticks: 0,
                    reason: format!("Trajectory mode: {error:?}"),
                }
            }
        }
    }
}
