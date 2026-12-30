//! Host-facing values used by runtime commands and observations.

use crate::phenomenon::PhenomenonId;

/// An owned property value supplied to content when creating a Phenomenon.
/// The host contract imposes no type or property validity policy.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonPropertyValue {
    pub id: String,
    pub value: InspectableValue,
}

/// An owned observation of one content-defined Phenomenon property.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonPropertySnapshot {
    pub id: String,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub enum InspectableValue {
    None,
    Scalar(f64),
    Vector(Vec<f64>),
    Text(String),
    PhenomenonRef(PhenomenonId),
    Record {
        type_name: String,
        fields: Vec<(String, InspectableValue)>,
    },
    Sequence(Vec<InspectableValue>),
    Opaque {
        type_name: String,
        summary: String,
    },
}
