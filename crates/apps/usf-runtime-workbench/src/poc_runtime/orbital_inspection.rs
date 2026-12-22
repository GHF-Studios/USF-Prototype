//! POC projection from orbital semantic state to the runtime inspection API.

use crate::runtime_api::InspectableValue;
use usf_poc::{
    orbit::OrbitalElements,
    orbital::{
        OrbitalSemanticStateInstance, ACTIVE_MODEL_PROPERTY_ID, BARYCENTER_PROPERTY_ID,
        BARYCENTER_VELOCITY_PROPERTY_ID, ELEMENTS_PROPERTY_ID, ORBITAL_STATE_TYPE_NAME,
        PAIR_PROPERTY_ID, SOURCE_FIELD_PROPERTY_ID,
    },
};

pub(crate) use usf_poc::orbital::ORBITAL_STATE_DEFINITION_ID;

/// Project the POC semantic value to the shared runtime inspection contract.
pub fn orbital_semantic_state_value(state: &OrbitalSemanticStateInstance) -> InspectableValue {
    let subject_pair = state.subject().pair();
    let source_field = state.subject().source_field();
    let state = state.state();
    let elements = state
        .elements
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
        type_name: ORBITAL_STATE_TYPE_NAME.into(),
        fields: vec![
            (
                ACTIVE_MODEL_PROPERTY_ID.into(),
                InspectableValue::Text(state.active_model.identifier().into()),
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
                InspectableValue::Vector(state.barycenter.0.to_vec()),
            ),
            (
                BARYCENTER_VELOCITY_PROPERTY_ID.into(),
                InspectableValue::Vector(state.barycenter_velocity.0.to_vec()),
            ),
        ],
    }
}
