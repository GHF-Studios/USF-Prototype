//! Runtime interaction contract for hosted Universe content.

use std::sync::Arc;

use crate::definition::DefinitionInventory;
use crate::{
    AddressedPosition,
    phenomenon::{PhenomenonId, RealizationId},
    semantic_state::SemanticStateId,
    Scale, ScalePathAddress, UniverseState,
};

/// A request for a content-defined view of the current Universe State.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservationContext {
    /// Active scale identity. Presentation scope is carried separately.
    pub scale: ScaleSelection,
    /// How scale-local realizations are presented around the active scale.
    pub presentation: ScalePresentation,
    /// Ask the content runtime to include triangulated spatial geometry in
    /// this observation. Expensive display geometry is omitted when no visible
    /// workbench layer needs it.
    pub include_spatial_geometry: bool,
    /// Scale-local observation point together with its complete nested address.
    /// `location` remains the local numeric value used by field samplers and
    /// existing providers; this address is what lets content resolve which
    /// region that value belongs to without flattening scales into a float.
    pub addressed_location: Option<AddressedPosition>,
    pub location: Vec<f64>,
    pub radius: f64,
    pub selected_phenomenon: Option<PhenomenonId>,
    /// Optional exact local realization selected within that Phenomenon.
    pub selected_realization: Option<RealizationId>,
}

impl ObservationContext {
    pub fn is_composite(&self) -> bool {
        self.presentation == ScalePresentation::Nested
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ScaleSelection {
    /// Let the active content choose its normal observation scale.
    #[default]
    Default,
    /// Observe one exact content-defined scale label.
    Specific(String),
}

impl ScaleSelection {
    pub fn specific(&self) -> Option<&str> {
        match self {
            Self::Specific(scale) => Some(scale),
            Self::Default => None,
        }
    }
}

/// Presentation of scale-local models around one active scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScalePresentation {
    /// Compose the active model with its coarser realization ancestors.
    #[default]
    Nested,
    /// Show only the active scale-local model.
    ScaleLocal,
}

/// Observation and mutation operations exposed by one authored Universe.
pub trait RuntimeAccess: UniverseState<Error = RuntimeError> {
    /// Descriptions belonging to the exact authored definition that created
    /// this runtime state.
    fn definition_inventory(&self) -> DefinitionInventory;
    /// Return a content-defined projection of the current Universe State.
    fn observe(&self, context: &ObservationContext) -> UniverseSnapshot;
    /// Prepare content-owned scale-local state for an addressed observation.
    /// Returns true when the accepted/materialized view changed and should be
    /// observed again in the same frame. Content that has no view-driven
    /// materialization can keep the default no-op.
    fn prepare_observation(&mut self, _context: &ObservationContext) -> bool {
        false
    }
    /// Sample one declared Field at one address. Spatial layouts and the
    /// number of samples belong to the requesting representation, not to the
    /// Universe observation contract.
    fn sample_field(
        &self,
        field_id: &str,
        scale: &str,
        location: &[f64],
    ) -> Result<Option<InspectableValue>, RuntimeError>;
    /// Sample one Field at a batch of addresses, returning one result per
    /// input address in the same order. Hosts with direct access to the Field
    /// representation can resolve it once for the whole batch; the default
    /// preserves compatibility by forwarding individual samples.
    fn sample_field_batch(
        &self,
        field_id: &str,
        scale: &str,
        locations: &[&[f64]],
    ) -> Result<Vec<Option<InspectableValue>>, RuntimeError> {
        locations
            .iter()
            .map(|location| self.sample_field(field_id, scale, location))
            .collect()
    }
    /// Apply content-defined intent. Content validates types, properties, and
    /// lifecycle rules and allocates identities for newly created Phenomena.
    fn apply(&mut self, command: RuntimeCommand) -> Result<RuntimeCommandOutcome, RuntimeError>;
}

/// A state-changing operation available to a runtime host.
///
/// Commands affect the instantiated Universe State. They do not alter its
/// `UniverseDefinition` or the code that will instantiate future runs.
#[derive(Clone, Debug, PartialEq)]
pub enum RuntimeCommand {
    SetPhenomenonProperty {
        phenomenon_id: PhenomenonId,
        /// Select an exact scale-local realization when the content exposes
        /// more than one realization for a logical Phenomenon.
        realization_id: Option<RealizationId>,
        /// Target one scale-local manifestation of the logical Phenomenon.
        scale: String,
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
        /// Scale-local destination for the new manifestation.
        scale: String,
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
    /// Request removal of one Field procedure by its own identity. Content
    /// decides whether the procedure can be removed and what linked accepted
    /// state must change with it.
    RemoveFieldContribution {
        field_id: String,
        scale: String,
        procedure_id: String,
    },
    /// Request a content-validated change to one observed semantic-state
    /// instance. This ID targets an instance, not its definition. Subject
    /// identities come from the corresponding snapshot and are validated by
    /// content; they do not imply ownership or transition power.
    SetSemanticStateValue {
        semantic_state_id: SemanticStateId,
        subject: SemanticSubjectSnapshot,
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
    /// Scale-local clock and coordinate context at the observed canonical
    /// epoch. Snapshot values belonging to a scale use that scale's local
    /// coordinate frame unless their content says otherwise.
    pub scale_contexts: Vec<ScaleObservationContext>,
    /// The scale selected by this observation request, if any.
    pub selected_scale: Option<String>,
    /// Bounds of the observed Universe context, if content can derive them.
    pub spatial_extent: Option<SpatialExtent>,
    pub fields: Vec<FieldSnapshot>,
    pub field_contributions: Vec<FieldContributionSnapshot>,
    pub semantic_states: Vec<SemanticStateSnapshot>,
    /// Persistent state of composed stateful mechanisms, when the content has
    /// any to expose. Stateless functions do not appear here.
    pub mechanism_states: Vec<MechanismStateSnapshot>,
    /// Logical Phenomena, each represented once regardless of how many local
    /// scale models they expose.
    pub phenomena: Vec<PhenomenonSnapshot>,
    /// Scale-local models of logical Phenomena. A model is an ECS-facing
    /// manifestation; its identity and scale do not define the Phenomenon.
    pub phenomenon_models: Vec<PhenomenonModelSnapshot>,
    /// Content-provided spatial geometry for generic inspection and
    /// representation. Vertices remain in the declared scale-local chart;
    /// triangle connectivity describes the current presentation surface and
    /// is not authoritative Field storage.
    pub spatial_geometry: Vec<SpatialGeometrySnapshot>,
    /// Content-authored relations between logical Phenomena. Relation names
    /// carry no Core policy; `refines` and `part-of` may have different
    /// semantics and must not be collapsed into one parent pointer.
    pub phenomenon_relations: Vec<PhenomenonRelationSnapshot>,
    /// Content-authored relations between scale-local realizations. These
    /// mappings are not view transforms and do not imply shared coordinates.
    pub realization_relations: Vec<RealizationRelationSnapshot>,
    /// Content-provided time-stamped world-space observations. Core does not
    /// generate or persist them, and they imply no physics or display mode.
    pub trajectories: Vec<TrajectorySnapshot>,
}

/// A scale-local geometric presentation of one logical Phenomenon.
#[derive(Clone, Debug, PartialEq)]
pub struct SpatialGeometrySnapshot {
    pub phenomenon_id: PhenomenonId,
    /// Identity of this local realization when the content exposes one.
    pub realization_id: Option<RealizationId>,
    /// Scale-path identity of the observed local region, when the content
    /// represents geometry through Core's addressed scale hierarchy.
    pub realization_address: Option<ScalePathAddress>,
    pub scale: String,
    pub name: String,
    /// Bounds of this realization's local chart, independent of the sampled
    /// surface vertices. A surface may occupy only part of its chart, and
    /// consumers need the chart bounds to compose finer realizations without
    /// stretching that surface to fill its parent region.
    pub local_bounds: Option<[[f64; 3]; 2]>,
    /// Optional sampling density used to extract the mesh from an authored
    /// implicit shape. This is diagnostic/source metadata, not a scale value.
    pub sampling_divisions: Option<usize>,
    pub vertices: Arc<[[f64; 3]]>,
    /// Triangle indices into `vertices`, grouped in triples.
    pub triangles: Arc<[[u32; 3]]>,
    /// Optional per-vertex sRGBA presentation color; empty uses the view default.
    pub vertex_colors: Arc<[[u8; 4]]>,
    /// Optional mesh-space morph from the immediately coarser realization.
    /// Both buffers use this realization's local chart and the same topology.
    /// The workbench derives the blend from the camera's continuous scale
    /// position; it is presentation data and never changes accepted state.
    pub parent_morph: Option<SurfaceMeshMorphSnapshot>,
    /// Optional parent-chart surface band that replaces coarse geometry
    /// around this realization's child region.
    pub child_transition_strip: Option<SurfaceMeshMorphSnapshot>,
}

/// Corresponding source and destination geometry for a continuous mesh LOD
/// transition. `source_vertices` and `target_vertices` have equal length and
/// share `triangles`; coordinates remain local to the accompanying model.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceMeshMorphSnapshot {
    /// Scale of the parent-to-child transition this morph belongs to.
    pub parent_scale: Scale,
    pub source_vertices: Arc<[[f64; 3]]>,
    pub target_vertices: Arc<[[f64; 3]]>,
    pub triangles: Arc<[[u32; 3]]>,
    /// For a parent transition strip, coarse geometry inside these bounds is
    /// replaced. `None` means this morph replaces the model's own mesh.
    pub replacement_bounds: Option<[[f64; 3]; 2]>,
}

/// A content-defined relation whose participants remain logical Phenomenon
/// identities, independent of their scale-local ECS manifestations.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonRelationSnapshot {
    pub kind: String,
    pub source: PhenomenonId,
    pub target: PhenomenonId,
    pub source_scale: String,
    pub target_scale: String,
    /// Optional bounded source region in the target scale's local chart.
    pub source_region_center: Option<[f64; 3]>,
    pub source_region_half_extent: Option<[f64; 3]>,
}

/// Content-authored relation between two local realizations. Geometry values
/// remain in their own charts; an optional bounded source region is described
/// in the target realization's chart.
#[derive(Clone, Debug, PartialEq)]
pub struct RealizationRelationSnapshot {
    pub kind: String,
    pub source: RealizationId,
    pub target: RealizationId,
    pub source_region_center: Option<[f64; 3]>,
    pub source_region_half_extent: Option<[f64; 3]>,
    /// Orientation basis of the source chart expressed in the target chart.
    pub source_basis_in_target: Option<[[f64; 3]; 3]>,
}

/// Persistent, content-authored state held by a mechanism instance.
#[derive(Clone, Debug, PartialEq)]
pub struct MechanismStateSnapshot {
    pub definition_id: String,
    pub scale: String,
    pub value: InspectableValue,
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
    pub scale: String,
    /// Local realization described by this state, when content distinguishes it.
    pub realization_id: Option<RealizationId>,
    pub subject: SemanticSubjectSnapshot,
    /// Content-derived world-space bound when this semantic value describes
    /// a spatial region, such as a recognized orbit.
    pub spatial_extent: Option<SpatialExtent>,
    pub value: InspectableValue,
    /// Top-level value properties accepted by this content instance's edit path.
    pub editable_property_ids: Vec<String>,
}

/// Content-provided scope of one semantic value. A Universe or relationship
/// scope is not re-encoded as a fake Phenomenon identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticSubjectSnapshot {
    Universe,
    Phenomenon(PhenomenonId),
    Relationship {
        kind: String,
        participants: Vec<SemanticSubjectParticipant>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticSubjectParticipant {
    Phenomenon(PhenomenonId),
    Field(String),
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
    /// Scale-local time and coordinate values of all points in this path.
    pub scale: String,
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

/// Field procedures exposed by a running content-defined Field. Their ids and
/// values describe the procedures themselves; they do not imply Phenomenon
/// membership or an ECS storage strategy.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldContributionSnapshot {
    pub field_id: String,
    pub scale: String,
    /// Current procedures are inspectable data, not a sampled grid.
    pub procedures: Vec<FieldProcedureSnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldProcedureSnapshot {
    pub id: String,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldEntrySnapshot {
    pub address: String,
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
    /// Content-supported representations this instance can transition to
    /// while retaining its logical identity.
    pub representation_targets: Vec<PhenomenonRepresentationTarget>,
}

/// One scale-local manifestation of a logical Phenomenon.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonModelSnapshot {
    pub phenomenon_id: PhenomenonId,
    pub realization_id: RealizationId,
    pub scale: String,
    /// Content-provided physical or spatial size of this local model.
    pub spatial_extent: Option<SpatialExtent>,
    /// Bounds of this model's local chart region, independent of its surface.
    pub local_bounds: Option<[[f64; 3]; 2]>,
}

/// Content-provided mapping context for one scale domain at one observation.
/// This describes coordinates and clock projection; it does not assert a
/// physical metric or relativistic proper time.
#[derive(Clone, Debug, PartialEq)]
pub struct ScaleObservationContext {
    pub scale: String,
    pub parent_scale: Option<String>,
    pub canonical_epoch: f64,
    pub local_epoch: f64,
    /// Local time units elapsed per canonical time unit after semantic progression.
    pub local_time_rate: f64,
    /// Change in that local-time rate per canonical time unit. This is a
    /// coordinate-map derivative, not a physical acceleration or proper-time claim.
    pub local_time_rate_acceleration: f64,
    /// Unit conversion from canonical clock units to local clock units.
    pub clock_unit_scale: f64,
    /// Dimensionless content-authored progression relative to that unit conversion.
    pub semantic_time_rate: f64,
    /// Canonical length units represented by one local spatial unit.
    pub canonical_length_per_local_unit: f64,
    /// Human-readable coordinate origin, when a nested domain has one.
    pub coordinate_origin: Option<PhenomenonId>,
    /// Content-defined coordinate frame identity.
    pub coordinate_frame: String,
    pub spatial_unit: String,
    pub time_unit: String,
    pub canonical_spatial_unit: String,
    pub canonical_time_unit: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhenomenonRepresentationTarget {
    pub type_id: String,
    pub name: String,
}
