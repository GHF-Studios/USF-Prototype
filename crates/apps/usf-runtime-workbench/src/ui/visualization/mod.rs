//! Workbench-only presentation data. Source identity and values stay in their
//! source domains; projection and drawing belong to representation consumers.
pub mod providers;
pub mod representations;

use crate::runtime_api::{
    InspectableValue, PhenomenonSnapshot, TrajectoryKind, TrajectorySnapshot,
};
use usf_core::{phenomenon::PhenomenonId, SemanticStateId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatasetKind {
    CoordinateFrame,
    StoredValues,
    WorldPoints,
    WorldVectors,
    WorldScalars,
    Trajectories,
    OrbitalSemantics,
    Phenomena,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceIdentity {
    PhenomenonProperty {
        phenomenon_id: PhenomenonId,
        property_id: String,
    },
    StoredField {
        field_id: String,
        address: String,
    },
    ComputedSample {
        field_id: String,
        // None means content sampled directly from Phenomena.
        source_field_id: Option<String>,
        address: String,
        probe_id: Option<u64>,
    },
    Trajectory {
        phenomenon_id: PhenomenonId,
        segment_id: u64,
        kind: TrajectoryKind,
    },
    OrbitalSemantics {
        semantic_state_id: SemanticStateId,
        definition_id: String,
        subject_ids: Vec<PhenomenonId>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoredValue {
    pub source: SourceIdentity,
    pub value: InspectableValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorldPoint {
    pub source: SourceIdentity,
    pub phenomenon_id: Option<PhenomenonId>,
    pub position: [f64; 3],
    pub label: String,
    pub weight: Option<f64>,
}

/// Errors remain sample-local and retain their probe/source identity.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldSample<T> {
    pub source: SourceIdentity,
    pub phenomenon_id: Option<PhenomenonId>,
    pub position: [f64; 3],
    pub value: Result<T, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trajectory {
    pub source: SourceIdentity,
    pub snapshot: TrajectorySnapshot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalElements {
    pub semi_major_axis: f64,
    pub eccentricity: f64,
    pub inclination: f64,
    pub longitude_ascending_node: f64,
    pub argument_periapsis: f64,
    pub mean_anomaly: f64,
}

/// Adapter over the POC's content-defined semantic state observation.
/// Angles are retained in source radians; other POC values have no assigned units.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalSemantics {
    pub source: SourceIdentity,
    pub active_model: String,
    pub pair: Vec<PhenomenonId>,
    pub barycenter: [f64; 3],
    pub barycenter_velocity: [f64; 3],
    pub elements: Option<OrbitalElements>,
}

/// Parent IDs are display associations. Selection is copied from observation.
#[derive(Clone, Debug, PartialEq)]
pub struct Phenomena {
    pub hierarchy: Vec<PhenomenonSnapshot>,
    pub selected: Option<PhenomenonSnapshot>,
    pub points: Vec<WorldPoint>,
    pub trajectories: Vec<Trajectory>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldGridLine {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub axis: usize,
    pub major: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dataset {
    CoordinateFrame(Vec<WorldGridLine>),
    StoredValues(Vec<StoredValue>),
    WorldPoints(Vec<WorldPoint>),
    WorldVectors(Vec<WorldSample<[f64; 3]>>),
    WorldScalars(Vec<WorldSample<f64>>),
    Trajectories(Vec<Trajectory>),
    OrbitalSemantics(OrbitalSemantics),
    Phenomena(Phenomena),
}

impl Dataset {
    pub fn kind(&self) -> DatasetKind {
        match self {
            Self::CoordinateFrame(_) => DatasetKind::CoordinateFrame,
            Self::StoredValues(_) => DatasetKind::StoredValues,
            Self::WorldPoints(_) => DatasetKind::WorldPoints,
            Self::WorldVectors(_) => DatasetKind::WorldVectors,
            Self::WorldScalars(_) => DatasetKind::WorldScalars,
            Self::Trajectories(_) => DatasetKind::Trajectories,
            Self::OrbitalSemantics(_) => DatasetKind::OrbitalSemantics,
            Self::Phenomena(_) => DatasetKind::Phenomena,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VisualizationData {
    pub provider: providers::ProviderRequest,
    pub label: String,
    pub description: String,
    /// None means no content-declared unit. Never infer physical units here.
    pub declared_unit: Option<String>,
    pub data: Dataset,
}
