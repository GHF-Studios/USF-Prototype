//! POC orbital recognition, independent of the model used to advance motion.

use crate::{
    gravity::PointMass,
    orbit::{self, OrbitPair, OrbitalElements},
};

pub(crate) const ENTRY_TICKS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticPairClassification {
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

/// Stateful recognition evidence. This type does not advance Phenomena or
/// choose which evolution model is authoritative.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrbitalClassifier {
    entry_evidence: u8,
}

impl OrbitalClassifier {
    /// Stable content identity shared with the authored definition inventory.
    pub const DEFINITION_ID: &'static str = "orbital-classifier";
    /// Phenomenon types this classifier can currently inspect.
    pub const INPUT_PHENOMENON_TYPE_IDS: &'static [&'static str] =
        &[crate::phenomena::POINT_MASS_TYPE_ID];

    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(
        &mut self,
        masses: &[PointMass],
        gravitational_constant: f64,
    ) -> ClassificationObservation {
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

        match orbit::elements_from_state(pair, masses, gravitational_constant) {
            Ok((elements, barycenter, barycenter_velocity)) => {
                self.entry_evidence = self.entry_evidence.saturating_add(1);
                ClassificationObservation {
                    candidate: Some(EllipticPairClassification {
                        pair,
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

    pub fn reset(&mut self) {
        self.entry_evidence = 0;
    }
}
