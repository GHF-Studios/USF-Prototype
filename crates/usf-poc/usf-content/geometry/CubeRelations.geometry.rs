use crate::usf_content::scales::PocScale;
use usf_core::{PhenomenonId, RealizationId, SpatialChartId};

/// A bounded region in the target realization's local chart. Half-extents are
/// measured in target-chart units along the source chart's local axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRegion {
    pub center_in_target: [f64; 3],
    pub half_extent_in_target: [f64; 3],
    pub basis_in_target: [[f64; 3]; 3],
}

impl ScaleRegion {
    pub fn is_valid(self) -> bool {
        self.center_in_target.iter().all(|value| value.is_finite())
            && self
                .half_extent_in_target
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && (0..3).all(|left| {
                (0..3).all(|right| {
                    let dot = (0..3)
                        .map(|row| {
                            self.basis_in_target[row][left] * self.basis_in_target[row][right]
                        })
                        .sum::<f64>();
                    let expected = if left == right { 1.0 } else { 0.0 };
                    dot.is_finite() && (dot - expected).abs() <= 1.0e-9
                })
            })
    }

    pub fn is_contained_in_box(self, center: [f64; 3], half_extent: [f64; 3]) -> bool {
        if !self.is_valid()
            || center.iter().any(|value| !value.is_finite())
            || half_extent
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.0)
        {
            return false;
        }
        let tolerance = half_extent.iter().copied().fold(1.0_f64, f64::max) * 1.0e-9;
        (0..8).all(|corner| {
            let point = std::array::from_fn::<_, 3, _>(|axis| {
                self.center_in_target[axis]
                    + (0..3)
                        .map(|source_axis| {
                            self.basis_in_target[axis][source_axis]
                                * self.half_extent_in_target[source_axis]
                                * if corner & (1 << source_axis) == 0 {
                                    -1.0
                                } else {
                                    1.0
                                }
                        })
                        .sum::<f64>()
            });
            (0..3).all(|axis| (point[axis] - center[axis]).abs() <= half_extent[axis] + tolerance)
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CubePhenomenonRelationKind {
    /// The source is an intrinsic bounded constituent region of the target.
    PartOf,
    /// The source is attached to the target, but does not partition it.
    AttachedTo,
}

impl CubePhenomenonRelationKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PartOf => "part-of",
            Self::AttachedTo => "attached-to",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubePhenomenonRelation {
    pub kind: CubePhenomenonRelationKind,
    pub source: PhenomenonId,
    pub target: PhenomenonId,
    pub source_realization: RealizationId,
    pub target_realization: RealizationId,
    pub source_scale: PocScale,
    pub target_scale: PocScale,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeSpatialChartMapping {
    pub source: SpatialChartId,
    pub target: SpatialChartId,
    /// One source-chart coordinate unit expressed in target-chart units.
    pub source_units_in_target: f64,
    /// Optional finite aperture represented by the source chart.
    pub source_region_in_target: ScaleRegion,
}

/// A coordinate chart belongs to a scale domain, not to a physical object.
/// A chart may therefore be a pass-through ancestor with no cube realization.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeChartDefinition {
    pub id: SpatialChartId,
    pub scale: PocScale,
    pub name: String,
    /// Finite support in chart-local coordinates. This is independent of
    /// geometry or Field procedures currently materialized in the chart.
    pub local_center: [f64; 3],
    pub local_half_extent: [f64; 3],
}

impl CubeChartDefinition {
    pub fn is_valid(&self) -> bool {
        self.local_center.iter().all(|value| value.is_finite())
            && self
                .local_half_extent
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
    }
}
