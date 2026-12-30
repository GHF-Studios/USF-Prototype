//! Backend-free observations of authored Universe state.

use super::{InspectableValue, PhenomenonPropertySnapshot};
use crate::{
    phenomenon::{PhenomenonId, RealizationId, SpatialChartId},
    semantic_state::SemanticStateId,
};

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
    /// Bounds in one coordinate chart, if content can derive them. A mixed
    /// observation spanning unrelated local charts has no single extent.
    pub spatial_extent: Option<SpatialExtent>,
    pub fields: Vec<FieldSnapshot>,
    pub field_contributions: Vec<FieldContributionSnapshot>,
    pub semantic_states: Vec<SemanticStateSnapshot>,
    /// Persistent state of composed stateful mechanisms, when the content has
    /// any to expose. Stateless functions do not appear here.
    pub mechanism_states: Vec<MechanismStateSnapshot>,
    pub phenomena: Vec<PhenomenonSnapshot>,
    /// Content-provided spatial geometry for generic inspection and
    /// representation. Vertices remain in the declared scale-local chart;
    /// triangle connectivity describes the current presentation surface and
    /// is not authoritative Field storage.
    pub spatial_geometry: Vec<SpatialGeometrySnapshot>,
    /// Content-authored relations between logical Phenomena. Relation names
    /// carry no Core policy; `refines` and `part-of` may have different
    /// semantics and must not be collapsed into one parent pointer.
    pub phenomenon_relations: Vec<PhenomenonRelationSnapshot>,
    /// Content-authored mappings between scale-local spatial charts. These
    /// carry chart geometry for composition and are distinct from logical
    /// Phenomenon relations; they imply neither ownership nor semantic links.
    pub spatial_charts: Vec<SpatialChartSnapshot>,
    pub spatial_chart_mappings: Vec<SpatialChartMappingSnapshot>,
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
    /// Coordinate chart containing this realization's geometry.
    pub chart_id: Option<SpatialChartId>,
    pub scale: String,
    pub name: String,
    pub vertices: Vec<[f64; 3]>,
    /// Triangle indices into `vertices`, grouped in triples.
    pub triangles: Vec<[u32; 3]>,
}

/// A coordinate chart that may exist without a physical realization or
/// renderable geometry. This lets scale/world-generation ancestry remain
/// explicit without manufacturing a Phenomenon or Field contribution.
#[derive(Clone, Debug, PartialEq)]
pub struct SpatialChartSnapshot {
    pub id: SpatialChartId,
    pub scale: String,
    pub name: String,
    /// Optional finite region in this chart's own coordinates. It belongs to
    /// the chart definition, not to whichever geometry happens to occupy it.
    pub local_bounds: Option<SpatialChartBoundsSnapshot>,
}

/// Axis-aligned finite support declared for a spatial chart. An absent value
/// means the chart has no authored finite extent; consumers must not infer one
/// from a mesh or other current realization.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialChartBoundsSnapshot {
    pub center: [f64; 3],
    pub half_extent: [f64; 3],
}

/// A content-defined relation whose participants remain logical Phenomenon
/// identities, independent of their scale-local ECS manifestations.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonRelationSnapshot {
    pub kind: String,
    pub source: PhenomenonId,
    pub target: PhenomenonId,
    /// Scale-local endpoints when this relation binds particular realizations.
    pub source_realization: Option<RealizationId>,
    pub target_realization: Option<RealizationId>,
    pub source_scale: String,
    pub target_scale: String,
}

/// Content-authored spatial mapping between two local charts. Geometry
/// values remain in their own charts. The region center is in the target
/// chart; half-extents are measured along source-chart axes, in target-chart
/// units, and `source_basis_in_target` maps those axes into the target chart.
/// This mapping says nothing about whether the Phenomena are the same object
/// or whether one is part of the other. The optional center and half-extents
/// carry region information; consumers that need a bounded region require
/// both. The optional basis describes the orientation needed to transform
/// coordinates. Missing values mean that the mapping does not provide that
/// information, not that it is zero or identity.
#[derive(Clone, Debug, PartialEq)]
pub struct SpatialChartMappingSnapshot {
    pub source: SpatialChartId,
    pub target: SpatialChartId,
    /// One source-chart coordinate unit expressed in target-chart units.
    pub source_units_in_target: f64,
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

/// A content-defined semantic value concerning any content-defined subject.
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
    /// One Field procedure can be classified before it is represented by a Phenomenon.
    FieldProcedure {
        field_id: String,
        procedure_id: String,
    },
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

/// Spherical bound in one scale-local coordinate frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialExtent {
    /// `None` means the scale's default frame. `Some` identifies a local chart
    /// when equal numeric coordinates may describe different regions.
    pub chart_id: Option<SpatialChartId>,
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
    /// Procedures exposed by this content's inspection projection. This is
    /// not a sampled grid and does not promise that every typed
    /// `Field::Procedures` representation is enumerable.
    pub procedures: Vec<FieldProcedureSnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldProcedureSnapshot {
    pub id: String,
    pub value: InspectableValue,
    /// Whether the observed runtime currently accepts
    /// `RuntimeCommand::RemoveFieldContribution` for this procedure.
    pub removable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldEntrySnapshot {
    pub address: String,
    pub value: InspectableValue,
}

/// Content-authored properties, label/classification, and display association for an actor.
/// Parentage here is observational metadata; it does not define generative rules.
#[derive(Clone, Debug, PartialEq)]
pub struct PhenomenonSnapshot {
    pub id: PhenomenonId,
    /// Local realization represented by this row, when content distinguishes it.
    pub realization_id: Option<RealizationId>,
    /// Scale-local coordinates and state ownership for this manifestation.
    pub scale: String,
    /// Optional authored type identity; no Core validation is implied.
    pub type_id: Option<String>,
    pub properties: Vec<PhenomenonPropertySnapshot>,
    /// Top-level properties accepted by this instance's runtime edit path.
    pub editable_property_ids: Vec<String>,
    /// Top-level properties accepted when the host requests a copy of this
    /// Phenomenon. This can differ from editability and from displayed data.
    pub creation_property_ids: Vec<String>,
    pub name: String,
    pub kind: String,
    pub parent_id: Option<PhenomenonId>,
    /// Content-provided physical or spatial size, when one is defined.
    pub spatial_extent: Option<SpatialExtent>,
    /// Content-supported representations this instance can transition to
    /// while retaining its logical identity.
    pub representation_targets: Vec<PhenomenonRepresentationTarget>,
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
