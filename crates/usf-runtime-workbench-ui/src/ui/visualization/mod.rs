//! Workbench-only presentation data. Source identity and values stay in their
//! source domains; projection and drawing belong to representation consumers.
pub mod provider_config;
pub mod providers;
pub mod representations;

use crate::runtime::{
    InspectableValue, SpatialGeometrySnapshot, TrajectoryKind, TrajectorySnapshot,
};
use std::sync::Arc;
use usf_core::phenomenon::{PhenomenonId, RealizationId};

/// Workbench-selected world locations at which a computed Field is sampled.
/// This query config belongs to the provider request, not the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamplingPlane {
    Volume,
    Xy,
    Xz,
    Yz,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldSamplingLayout {
    pub plane: SamplingPlane,
    /// Follow the observed spatial extent of the currently selected scale.
    pub fit_scale_extent: bool,
    /// Used when scale fitting is disabled.
    pub half_extent: [f64; 3],
    pub counts: [usize; 3],
}

impl Default for FieldSamplingLayout {
    fn default() -> Self {
        Self {
            plane: SamplingPlane::Volume,
            fit_scale_extent: true,
            half_extent: [8.0; 3],
            counts: [9; 3],
        }
    }
}

impl FieldSamplingLayout {
    pub fn locations(self, origin: [f64; 3], scale_radius: Option<f64>) -> Vec<[f64; 3]> {
        let counts = self.counts.map(|count| count.clamp(1, 15));
        let fitted_half_extent = scale_radius
            .filter(|radius| radius.is_finite() && *radius > 0.0)
            .map_or(self.half_extent, |radius| [radius * 1.25; 3]);
        let configured_half_extent = if self.fit_scale_extent {
            fitted_half_extent
        } else {
            self.half_extent
        };
        let half_extent = configured_half_extent.map(|extent| {
            if extent.is_finite() {
                extent.abs().min(1.0e9)
            } else {
                0.0
            }
        });
        let spacing = std::array::from_fn::<_, 3, _>(|axis| {
            if counts[axis] > 1 && half_extent[axis] > 0.0 {
                2.0 * half_extent[axis] / (counts[axis] - 1) as f64
            } else {
                1.0
            }
        });
        let center = std::array::from_fn::<_, 3, _>(|axis| {
            let coordinate = if origin[axis].is_finite() {
                origin[axis]
            } else {
                0.0
            };
            (coordinate / spacing[axis]).round() * spacing[axis]
        });
        let fixed_axis = match self.plane {
            SamplingPlane::Xy => Some(2),
            SamplingPlane::Xz => Some(1),
            SamplingPlane::Yz => Some(0),
            SamplingPlane::Volume => None,
        };
        let ranges = std::array::from_fn::<_, 3, _>(|axis| {
            if fixed_axis == Some(axis) {
                1
            } else {
                counts[axis]
            }
        });
        let mut locations = Vec::with_capacity(ranges.into_iter().product());
        for z in 0..ranges[2] {
            for y in 0..ranges[1] {
                for x in 0..ranges[0] {
                    let indices = [x, y, z];
                    locations.push(std::array::from_fn(|axis| {
                        if fixed_axis == Some(axis) || counts[axis] == 1 {
                            center[axis]
                        } else {
                            let fraction =
                                indices[axis] as f64 / (counts[axis] - 1) as f64 * 2.0 - 1.0;
                            center[axis] + fraction * half_extent[axis]
                        }
                    }));
                }
            }
        }
        locations
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatasetKind {
    CoordinateFrame,
    StoredValues,
    WorldPoints,
    WorldVectors,
    WorldScalars,
    Trajectories,
    SpatialGeometry,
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
    ComputedField {
        field_id: String,
        address: String,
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
    pub realization_id: Option<usf_core::phenomenon::RealizationId>,
    pub scale: String,
    pub position: [f64; 3],
    /// Physical sphere radius, when supplied by the source Phenomenon.
    pub radius: Option<f64>,
    pub label: String,
    pub weight: Option<f64>,
}

/// One positioned observation, independent of how its source stores the field.
///
/// Dense grids, tree leaves, analytical functions, and aggregated sources can
/// all feed point-based renderers by exposing their sample positions and values.
/// This contract does not carry cell bounds or connectivity, so the current
/// frontend cannot draw raw voxel/cell geometry without a richer dataset.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldSample<T> {
    pub source: SourceIdentity,
    pub phenomenon_id: Option<PhenomenonId>,
    pub realization_id: Option<usf_core::phenomenon::RealizationId>,
    pub scale: Option<String>,
    pub position: [f64; 3],
    pub value: Result<T, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trajectory {
    pub source: SourceIdentity,
    pub snapshot: TrajectorySnapshot,
}

/// Generic triangulated spatial presentation supplied by accepted content.
/// The UI owns display choices; vertices and connectivity come from the
/// content's geometric representation.
#[derive(Clone, Debug, PartialEq)]
pub struct SpatialGeometry {
    pub snapshot: SpatialGeometrySnapshot,
    /// Mesh-derived edge adjacency reused across camera redraws.
    pub topology: Arc<[SurfaceEdge]>,
    /// Per-view projection. It does not alter content's local coordinates or
    /// accepted simulation state.
    pub projection: GeometryViewProjection,
    /// Immediate finer region that can replace this surface in the current
    /// single-ancestry composite proof.
    pub child_region: Option<ChildRegion>,
}

/// One undirected mesh edge and the triangles that share it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceEdge {
    pub vertices: [u32; 2],
    pub adjacent_triangles: Arc<[u32]>,
}

/// A content-authored 3D child volume expressed in its parent realization's
/// local chart. It is independent of either mesh's vertices or tessellation.
#[derive(Clone, Debug, PartialEq)]
pub struct ChildRegion {
    pub realization_id: RealizationId,
    pub center: [f64; 3],
    pub half_extent: [f64; 3],
    /// Source chart basis vectors expressed in the parent chart (columns).
    pub basis: [[f64; 3]; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct GeometryViewProjection {
    /// Row-major affine linear component from local chart to view chart.
    pub linear: [[f64; 3]; 3],
    pub translation: [f64; 3],
    pub(crate) steps: Vec<ProjectionStep>,
    pub draw_order: i32,
    pub visible: bool,
    pub omission_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProjectionStep {
    pub linear: [[f64; 3]; 3],
    /// Scale-only mappings are common for nested address charts. Keeping the
    /// diagonal form avoids nine matrix products for every vertex and step.
    pub diagonal_scale: Option<[f64; 3]>,
    pub translation: [f64; 3],
}

impl GeometryViewProjection {
    pub fn point(&self, point: [f64; 3]) -> Option<[f64; 3]> {
        if !self.visible {
            return None;
        }
        let mut projected = point;
        for step in &self.steps {
            projected = apply_projection_step(step, projected);
        }
        projected = std::array::from_fn(|row| {
            (0..3)
                .map(|column| self.linear[row][column] * projected[column])
                .sum::<f64>()
                + self.translation[row]
        });
        projected
            .iter()
            .all(|coordinate| coordinate.is_finite())
            .then_some(projected)
    }

    pub fn vector(&self, vector: [f64; 3]) -> Option<[f64; 3]> {
        if !self.visible {
            return None;
        }
        let mut projected = vector;
        for step in &self.steps {
            projected = if let Some(scale) = step.diagonal_scale {
                std::array::from_fn(|axis| scale[axis] * projected[axis])
            } else {
                std::array::from_fn(|row| {
                    (0..3)
                        .map(|column| step.linear[row][column] * projected[column])
                        .sum::<f64>()
                })
            };
        }
        projected = std::array::from_fn(|row| {
            (0..3)
                .map(|column| self.linear[row][column] * projected[column])
                .sum::<f64>()
        });
        projected
            .iter()
            .all(|coordinate| coordinate.is_finite())
            .then_some(projected)
    }

    /// Builds one recentered affine transform for a local geometry chart.
    /// The chart origin is mapped through the full bounded path; vertex
    /// offsets then use the composed linear part, avoiding a scale-depth walk
    /// for every mesh vertex without composing large chart translations.
    pub(crate) fn around(&self, origin: [f64; 3]) -> Option<RelativeProjection> {
        let center = self.point(origin)?;
        let mut linear = identity_projection_basis();
        for step in &self.steps {
            linear = multiply_projection_basis(step.linear, linear);
        }
        linear = multiply_projection_basis(self.linear, linear);
        linear
            .iter()
            .flatten()
            .all(|coordinate| coordinate.is_finite())
            .then_some(RelativeProjection {
                origin,
                center,
                linear,
            })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RelativeProjection {
    origin: [f64; 3],
    center: [f64; 3],
    linear: [[f64; 3]; 3],
}

impl RelativeProjection {
    pub(crate) fn point(self, point: [f64; 3]) -> Option<[f64; 3]> {
        let offset: [f64; 3] = std::array::from_fn(|axis| point[axis] - self.origin[axis]);
        let projected = std::array::from_fn(|row| {
            self.center[row]
                + (0..3)
                    .map(|column| self.linear[row][column] * offset[column])
                    .sum::<f64>()
        });
        projected
            .iter()
            .all(|coordinate| coordinate.is_finite())
            .then_some(projected)
    }
}

fn identity_projection_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

fn multiply_projection_basis(left: [[f64; 3]; 3], right: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            (0..3)
                .map(|inner| left[row][inner] * right[inner][column])
                .sum()
        })
    })
}

fn apply_projection_step(step: &ProjectionStep, point: [f64; 3]) -> [f64; 3] {
    if let Some(scale) = step.diagonal_scale {
        return std::array::from_fn(|axis| scale[axis] * point[axis] + step.translation[axis]);
    }
    std::array::from_fn(|row| {
        (0..3)
            .map(|column| step.linear[row][column] * point[column])
            .sum::<f64>()
            + step.translation[row]
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldGridLine {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub axis: usize,
    pub major: bool,
    /// Distance fade applied by the chunk loader.
    pub opacity: f32,
    /// Scale exponent offset from the active chart in composite mode.
    pub scale_offset: i8,
    /// Observer position in this line's own scale-local chart.
    pub chart_anchor: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dataset {
    CoordinateFrame(Arc<[WorldGridLine]>),
    StoredValues(Vec<StoredValue>),
    WorldPoints(Vec<WorldPoint>),
    WorldVectors(Vec<WorldSample<[f64; 3]>>),
    WorldScalars(Vec<WorldSample<f64>>),
    Trajectories(Vec<Trajectory>),
    SpatialGeometry(Vec<SpatialGeometry>),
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
            Self::SpatialGeometry(_) => DatasetKind::SpatialGeometry,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VisualizationData {
    pub source: providers::ProviderRequest,
    pub label: String,
    pub description: String,
    /// None means no content-declared unit. Never infer physical units here.
    pub declared_unit: Option<String>,
    pub data: Dataset,
}
