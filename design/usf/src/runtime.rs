use crate::phenomenon::PhenomenonId;

/// A request for a content-defined view of the current Universe State.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationContext {
    pub scale: Option<String>,
    pub location: Vec<f64>,
    pub radius: f64,
    pub selected_phenomenon: Option<PhenomenonId>,
}

/// A definition authored against USF Core can create a live state for a run.
pub trait UniverseDefinition {
    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState>;
}

/// Minimal backend-neutral operations available to a runtime host.
pub trait UniverseState {
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot;
    fn apply(&mut self, command: RuntimeCommand) -> Result<(), RuntimeError>;
    fn step(&mut self) -> Result<(), RuntimeError>;
    fn reset(&mut self);
}

/// A state-changing operation available to a runtime host.
///
/// Commands affect the instantiated Universe State. They do not alter its
/// `UniverseDefinition` or the code that will instantiate future runs.
#[derive(Clone, Debug, PartialEq)]
pub enum RuntimeCommand {
    SetFieldValue {
        field_id: String,
        address: String,
        value: InspectableValue,
    },
    DuplicateSequenceItem {
        field_id: String,
        address: String,
        path: Vec<usize>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeError(pub String);

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RuntimeError {}

/// Owned, backend-free projection of a running Universe for generic tools.
#[derive(Clone, Debug, PartialEq)]
pub struct UniverseSnapshot {
    pub seed: u64,
    pub update_count: u64,
    pub status: String,
    pub scales: Vec<String>,
    pub fields: Vec<FieldSnapshot>,
    pub phenomena: Vec<PhenomenonSnapshot>,
    pub computed_field_samples: Vec<ComputedFieldSample>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSnapshot {
    pub id: String,
    pub name: String,
    pub address_type: String,
    pub value_type: String,
    pub entries: Vec<FieldEntrySnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldEntrySnapshot {
    pub address: String,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub enum InspectableValue {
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

/// Content-authored label/classification and a display association for an actor.
/// Parentage here is observational metadata; it does not define generative rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhenomenonSnapshot {
    pub id: PhenomenonId,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<PhenomenonId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComputedFieldSample {
    pub field_id: String,
    pub source_field_id: String,
    pub field_name: String,
    pub description: String,
    pub address: String,
    pub location: Vec<f64>,
    pub value: InspectableValue,
}
