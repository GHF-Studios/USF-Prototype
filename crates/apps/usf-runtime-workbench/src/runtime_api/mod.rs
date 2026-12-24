//! Backend-neutral runtime host and exchange contracts used by content and
//! runtime tools. Kept outside USF Core because its snapshots and commands are
//! an integration protocol, not the USF semantic vocabulary.

use usf_core::{SemanticStateId, phenomenon::PhenomenonId};

pub use usf_core::definition::DefinitionInventory;

/// A request for a content-defined view of the current Universe State.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationContext {
    pub scale: Option<String>,
    pub location: Vec<f64>,
    pub radius: f64,
    pub selected_phenomenon: Option<PhenomenonId>,
    pub field_probes: Vec<FieldProbe>,
}

/// A generic request to evaluate observable computed fields at one location.
///
/// The probe ID is returned with its sample so callers can correlate results
/// with the locations they requested, independent of result ordering. Every
/// observable computed field may return one sample for each probe; results are
/// identified by `(field_id, probe_id)`. IDs must be unique within one
/// `ObservationContext::field_probes` request. Location dimensionality is
/// defined by each field, so one field may accept a probe another rejects.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldProbe {
    pub id: u64,
    pub location: Vec<f64>,
}

/// A definition authored against USF Core can create a live state for a run.
pub trait UniverseDefinition {
    /// Return the explicit content inventory for this definition.
    fn inventory(&self) -> DefinitionInventory;

    /// Scale labels this definition uses, ordered from coarser to finer.
    /// An empty list means the definition has no scale-indexed state.
    fn spatial_scale_traversal(&self) -> Vec<i32>;

    fn instantiate(&self, seed: u64) -> Box<dyn UniverseState>;
}

/// Minimal backend-neutral operations available to a runtime host.
pub trait UniverseState {
    /// Return the ordinary center sample and any field samples requested by
    /// `context`. A field should return one response per explicit probe,
    /// including a sample-local error when that probe cannot be evaluated.
    /// Implementations may order results freely; callers correlate them by
    /// `(field_id, probe_id)`. A failed individual sample does not fail the
    /// containing observation.
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot;
    /// Apply content-defined intent. Content validates types, properties, and
    /// lifecycle rules and allocates identities for newly created Phenomena.
    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError>;
    fn step(&mut self) -> Result<(), RuntimeError>;
    fn reset(&mut self);
}

/// A state-changing operation available to a runtime host.
///
/// Commands affect the instantiated Universe State. They do not alter its
/// `UniverseDefinition` or the code that will instantiate future runs.
#[derive(Clone, Debug, PartialEq)]
pub enum RuntimeCommand {
    SetPhenomenonProperty {
        phenomenon_id: PhenomenonId,
        property_id: String,
        value: InspectableValue,
    },
    /// Ask content to replace one Phenomenon's typed manifestation while
    /// retaining its logical identity. Property/state transfer is content-defined.
    ReplacePhenomenonRepresentation {
        phenomenon_id: PhenomenonId,
        type_id: String,
    },
    CreatePhenomenon {
        type_id: String,
        properties: Vec<PhenomenonPropertyValue>,
    },
    RemovePhenomenon {
        phenomenon_id: PhenomenonId,
    },
    SetFieldValue {
        field_id: String,
        address: String,
        value: InspectableValue,
    },
    /// Request a content-validated change to one logical Field/Phenomenon
    /// contribution relation in the instantiated Universe State.
    SetFieldContributor {
        field_id: String,
        phenomenon_id: PhenomenonId,
        contributes: bool,
    },
    /// Request a content-validated change to one observed semantic-state
    /// instance. This ID targets an instance, not its definition. Subject
    /// identities come from the corresponding snapshot and are validated by
    /// content; they do not imply ownership or transition power.
    SetSemanticStateValue {
        semantic_state_id: SemanticStateId,
        subject_ids: Vec<PhenomenonId>,
        value: InspectableValue,
    },
    DuplicateSequenceItem {
        field_id: String,
        address: String,
        path: Vec<usize>,
    },
}

/// Content-reported result of a successful runtime command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeCommandOutcome {
    Applied,
    PhenomenonCreated(PhenomenonId),
    PhenomenonRepresentationChanged(PhenomenonId),
}

/// An owned property value supplied to content when creating a Phenomenon.
/// Core imposes no type or property validity policy.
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
    pub field_phenomenon_memberships: Vec<FieldPhenomenonMembershipSnapshot>,
    pub semantic_states: Vec<SemanticStateSnapshot>,
    pub phenomena: Vec<PhenomenonSnapshot>,
    pub computed_field_samples: Vec<ComputedFieldSample>,
    /// Content-provided time-stamped world-space observations. Core does not
    /// generate or persist them, and they imply no physics or display mode.
    pub trajectories: Vec<TrajectorySnapshot>,
}

/// A content-defined semantic value concerning zero or more Phenomena.
/// `id` identifies this instance; `definition_id` identifies its authored
/// value schema. Subject association is observational and implies no ownership
/// or authority.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticStateSnapshot {
    /// Stable identity of this semantic-state instance.
    pub id: SemanticStateId,
    /// ID of the authored semantic-state definition describing this value.
    pub definition_id: String,
    pub subject_ids: Vec<PhenomenonId>,
    /// Content-derived world-space bound when this semantic value describes
    /// a spatial region, such as a recognized orbit.
    pub spatial_extent: Option<SpatialExtent>,
    pub value: InspectableValue,
    /// Top-level value properties accepted by this content instance's edit path.
    pub editable_property_ids: Vec<String>,
}

/// Spherical world-space bound used to frame a physical or semantic entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialExtent {
    pub center: [f64; 3],
    pub radius: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrajectoryPoint {
    pub simulation_time: f64,
    pub position: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrajectorySnapshot {
    pub phenomenon_id: PhenomenonId,
    /// Content-defined segment identity, stable within this run. Segment IDs
    /// change at reset, discontinuous edits, and model handoffs.
    pub segment_id: u64,
    /// Presentation provenance label for the content-defined producing model.
    pub model: String,
    /// Distinguishes captured history, predicted motion, and idealized geometry.
    pub kind: TrajectoryKind,
    pub points: Vec<TrajectoryPoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrajectoryKind {
    History,
    Prediction,
    Geometry,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSnapshot {
    pub id: String,
    /// Scale label of this hosted Field representation. The same logical
    /// Field may have a separate representation at another scale.
    pub scale: String,
    pub name: String,
    /// Content-defined representation description. This does not imply a
    /// storage strategy; an analytical Field can have no enumerable entries.
    pub representation: String,
    pub address_type: String,
    pub value_type: String,
    /// Sampled address/value pairs this representation can enumerate. These
    /// are inspection hints, not necessarily stored data or the whole Field
    /// domain.
    pub entries: Vec<FieldEntrySnapshot>,
}

/// One content-authored relation between a logical Field and Phenomena.
/// Membership and edit eligibility are integration data; they do not imply
/// that each member has a manifestation at every Field representation scale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldPhenomenonMembershipSnapshot {
    pub field_id: String,
    pub phenomenon_ids: Vec<PhenomenonId>,
    /// Phenomenon type IDs accepted by this relation's content-owned edit path.
    pub editable_phenomenon_type_ids: Vec<String>,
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

/// Content-authored properties, label/classification, and display association for an actor.
/// Parentage here is observational metadata; it does not define generative rules.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonSnapshot {
    pub id: PhenomenonId,
    /// Optional authored type identity; no Core validation is implied.
    pub type_id: Option<String>,
    pub properties: Vec<PhenomenonPropertySnapshot>,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<PhenomenonId>,
    /// Content-provided physical or spatial size, when one is defined.
    pub spatial_extent: Option<SpatialExtent>,
    /// Content-supported representations this instance can transition to
    /// while retaining its logical identity.
    pub representation_targets: Vec<PhenomenonRepresentationTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhenomenonRepresentationTarget {
    pub type_id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComputedFieldSample {
    pub field_id: String,
    /// `None` when content computes directly from Phenomena; `Some(id)` when
    /// the sample originates from an input Field.
    pub source_field_id: Option<String>,
    pub field_name: String,
    pub description: String,
    pub address: String,
    pub location: Vec<f64>,
    /// `None` denotes the context's ordinary center sample; `Some(id)` is a
    /// response to a corresponding `FieldProbe` request. Probe IDs are unique
    /// per request and scoped to this observation; combine with `field_id` to
    /// identify a response.
    pub probe_id: Option<u64>,
    /// A failed sample is local to this point and does not invalidate the
    /// containing Universe snapshot or other successful samples.
    pub result: Result<InspectableValue, String>,
}
