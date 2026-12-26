//! POC projection from accepted Semantic State to the runtime observation API.

use crate::{
    orbit::mechanics::OrbitalElements,
    usf_content::semantic_states::orbit::{
        OrbitalClassification, OrbitalSemanticStateInstance, BARYCENTER_PROPERTY_ID,
        BARYCENTER_VELOCITY_PROPERTY_ID, CLASSIFICATION_PROPERTY_ID, ELEMENTS_PROPERTY_ID,
        ORBITAL_CLASSIFICATION_TYPE_NAME, PAIR_PROPERTY_ID, SOURCE_FIELD_PROPERTY_ID,
    },
};
use usf_bevy_host::runtime_interface::InspectableValue;

/// Project the POC semantic value to the shared runtime inspection contract.
pub(super) fn orbital_semantic_state_value(
    state: &OrbitalSemanticStateInstance,
) -> InspectableValue {
    let subject_pair = state.subject().pair();
    let source_field = state.subject().source_field();
    let (classification, elements, barycenter, barycenter_velocity) = match state.state() {
        OrbitalClassification::GravitationalTrajectory => {
            ("gravitational-trajectory", None, None, None)
        }
        OrbitalClassification::EllipticPair {
            elements,
            barycenter,
            barycenter_velocity,
        } => (
            "elliptic-pair",
            Some(*elements),
            Some(*barycenter),
            Some(*barycenter_velocity),
        ),
    };
    let elements = elements
        .map(|elements| InspectableValue::Record {
            type_name: OrbitalElements::TYPE_NAME.into(),
            fields: elements
                .property_values()
                .into_iter()
                .map(|(id, value)| (id.into(), InspectableValue::Scalar(value)))
                .collect(),
        })
        .unwrap_or_else(|| InspectableValue::Record {
            type_name: OrbitalElements::TYPE_NAME.into(),
            fields: Vec::new(),
        });
    InspectableValue::Record {
        type_name: ORBITAL_CLASSIFICATION_TYPE_NAME.into(),
        fields: vec![
            (
                CLASSIFICATION_PROPERTY_ID.into(),
                InspectableValue::Text(classification.into()),
            ),
            (
                PAIR_PROPERTY_ID.into(),
                InspectableValue::Sequence(
                    subject_pair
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
                SOURCE_FIELD_PROPERTY_ID.into(),
                InspectableValue::Sequence(
                    source_field
                        .map(|field| vec![InspectableValue::Text(field.as_str().to_owned())])
                        .unwrap_or_default(),
                ),
            ),
            (ELEMENTS_PROPERTY_ID.into(), elements),
            (
                BARYCENTER_PROPERTY_ID.into(),
                barycenter
                    .map(|value| InspectableValue::Vector(value.0.to_vec()))
                    .unwrap_or_else(|| InspectableValue::Sequence(Vec::new())),
            ),
            (
                BARYCENTER_VELOCITY_PROPERTY_ID.into(),
                barycenter_velocity
                    .map(|value| InspectableValue::Vector(value.0.to_vec()))
                    .unwrap_or_else(|| InspectableValue::Sequence(Vec::new())),
            ),
        ],
    }
}
