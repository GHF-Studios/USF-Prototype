use crate::usf_content::phenomena::point_mass::PointMassState;
use usf_bevy_host::definition::ClassifierDefinition;
use usf_core::classifier::Classifier;

pub const DEFINITION_ID: &str = "spherical-mass-classifier";
pub const INPUT_PHENOMENON_TYPE_IDS: &[&str] =
    &[crate::usf_content::phenomena::point_mass::POINT_MASS_TYPE_ID];

/// Content-authored semantic result for a uniform spherical mass source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassClassification {
    pub radius: f64,
    pub average_density: f64,
    pub total_mass: f64,
}

/// Stateless recognition of the mass implied by a spherical Phenomenon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MassClassifier;

impl Classifier<PointMassState> for MassClassifier {
    type Output = Option<MassClassification>;

    fn classify(&mut self, state: &PointMassState) -> Self::Output {
        classify_sphere(state.radius, state.average_density)
    }
}

/// Inspectable declaration of the stateless mass classifier.
pub fn definition() -> ClassifierDefinition {
    ClassifierDefinition {
        id: DEFINITION_ID.into(),
        name: "Spherical mass classifier".into(),
        rust_type: std::any::type_name::<MassClassifier>().into(),
        description: "Derives total mass from a spherical Phenomenon's radius and average density."
            .into(),
        input_field_ids: Vec::new(),
        input_phenomenon_type_ids: INPUT_PHENOMENON_TYPE_IDS
            .iter()
            .map(|id| (*id).into())
            .collect(),
        result_rust_type: std::any::type_name::<Option<MassClassification>>().into(),
    }
}

/// Classify a uniform sphere from its physical extent and density.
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

/// Classify a PointMass state without constructing a classifier object.
pub fn classify(state: &PointMassState) -> Option<MassClassification> {
    MassClassifier.classify(state)
}
