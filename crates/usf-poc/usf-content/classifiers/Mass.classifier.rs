use crate::usf_content::{
    fields::mass::MassContribution, semantic_states::spherical_mass::SphericalMass,
};
use usf_core::classifier::Classifier;
use usf_core::definition::ClassifierDefinition;

pub const DEFINITION_ID: &str = "spherical-mass-classifier";
pub const INPUT_FIELD_IDS: &[&str] = &[crate::usf_content::fields::mass::MassField::DEFINITION_ID];

/// Recognizes the POC's parametric spherical procedures in one transition.
/// This is the first field-to-semantic proof, not an arbitrary-field shape
/// recognition algorithm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MassClassifier;

impl Classifier<MassContribution> for MassClassifier {
    type Output = Option<SphericalMass>;

    fn classify(&mut self, procedure: &MassContribution) -> Self::Output {
        let total_mass = procedure.total_mass()?;
        procedure.is_valid().then_some(SphericalMass {
            position: procedure.position,
            velocity: procedure.velocity,
            radius: procedure.radius,
            average_density: procedure.average_density,
            total_mass,
        })
    }
}

pub fn definition() -> ClassifierDefinition {
    ClassifierDefinition {
        id: DEFINITION_ID.into(),
        name: "Spherical mass classifier".into(),
        rust_type: std::any::type_name::<MassClassifier>().into(),
        description: "Recognizes the POC's one-transition parametric spherical density procedures as complete spherical-mass Semantic State.".into(),
        input_field_ids: INPUT_FIELD_IDS.iter().map(|id| (*id).into()).collect(),
        input_phenomenon_type_ids: Vec::new(),
        result_rust_type: std::any::type_name::<Option<SphericalMass>>().into(),
    }
}
