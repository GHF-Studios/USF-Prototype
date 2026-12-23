//! Workbench-only presentation data. Source identity and values stay in their
//! source domains; projection and drawing belong to representation consumers.
pub mod providers;
pub mod representations;

use crate::runtime_api::{InspectableValue, TrajectoryKind, TrajectorySnapshot};
use usf_core::phenomenon::PhenomenonId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatasetKind {
    CoordinateFrame,
    StoredValues,
    WorldPoints,
    WorldVectors,
    WorldScalars,
    Trajectories,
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
