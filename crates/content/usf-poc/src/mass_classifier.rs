use crate::phenomena::PointMassState;
use usf_core::classifier::Classifier;

/// Content-authored semantic result for a uniform spherical mass source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassClassification {
    pub radius: f64,
    pub average_density: f64,
    pub total_mass: f64,
}

/// Derives the scalar mass value Phenomena and interactions use from extent
/// and average density. It recognizes no shape other than this POC's sphere.
#[derive(Clone, Copy, Debug, Default)]
pub struct MassClassifier;

impl MassClassifier {
    pub const DEFINITION_ID: &'static str = "spherical-mass-classifier";
    pub const INPUT_PHENOMENON_TYPE_IDS: &'static [&'static str] =
        &[crate::phenomena::POINT_MASS_TYPE_ID];

    pub fn classify_sphere(radius: f64, average_density: f64) -> Option<MassClassification> {
        let total_mass = (4.0 / 3.0) * std::f64::consts::PI * radius.powi(3) * average_density;
        (radius.is_finite()
            && radius > 0.0
            && average_density.is_finite()
            && average_density >= 0.0
            && total_mass.is_finite())
        .then_some(MassClassification {
            radius,
            average_density,
            total_mass,
        })
    }

    pub fn classify_state(state: &PointMassState) -> Option<MassClassification> {
        Self::classify_sphere(state.radius, state.average_density)
    }
}

impl Classifier<PointMassState> for MassClassifier {
    type Output = Option<MassClassification>;

    fn classify(&mut self, state: &PointMassState) -> Self::Output {
        Self::classify_state(state)
    }
}
