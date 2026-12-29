use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::universes::poc::PocScale;
use usf_core::{PhenomenonId, RealizationId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CubeSceneKind {
    CosmicSolid,
    CosmicFractal,
    OrdinarySolid,
    OrdinaryFractal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeScaleDefinition {
    pub scale: PocScale,
    pub parent: Option<PocScale>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeRealizationDefinition {
    pub id: RealizationId,
    pub phenomenon: PhenomenonId,
    pub scale: PocScale,
    pub name: String,
    pub procedure: BoxProcedure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeSpatialChartMapping {
    pub source: RealizationId,
    pub target: RealizationId,
    /// The complete source realization occupies this bounded region in the
    /// target realization's local chart.
    pub source_region_in_target: ScaleRegion,
}

/// A bounded region is expressed in the target (coarser) chart. This remains
/// a content mapping; it is not a global coordinate conversion or mesh LOD.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRegion {
    pub center_in_target: [f64; 3],
    pub half_extent_in_target: [f64; 3],
    /// Orientation basis of the source chart expressed in the target chart.
    pub basis_in_target: [[f64; 3]; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubePartOfRelation {
    pub source: PhenomenonId,
    pub target: PhenomenonId,
    pub source_scale: PocScale,
    pub target_scale: PocScale,
}

/// One small geometric Universe Definition. Content chooses identities,
/// scale ancestry, local realizations, and relation meanings.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeUniverseDefinition {
    pub kind: CubeSceneKind,
    pub scales: Vec<CubeScaleDefinition>,
    pub realizations: Vec<CubeRealizationDefinition>,
    pub part_of: Vec<CubePartOfRelation>,
    pub spatial_chart_mappings: Vec<CubeSpatialChartMapping>,
    pub generation: CubeGenerationConfig,
}

/// Bounded, content-authored recursive generation for the cube proof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeGenerationConfig {
    /// Finest scale that this proof may materialize.
    pub current_scale: PocScale,
    /// Number of adjacent-scale child generations from the coarsest root.
    pub generation_depth: usize,
    /// Face child that continues the recursive branch at each generation.
    pub continuation_face: u8,
    /// Child half-extent as a fraction of its parent's local half-extent.
    pub child_half_extent_ratio: f64,
    /// Parent nodes expanded during one host tick.
    pub work_budget_per_step: usize,
    /// Maximum pending parent nodes awaiting expansion.
    pub max_frontier: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeFaceChild {
    pub face: u8,
    pub direction: [f64; 3],
    pub half_extent: [f64; 3],
}

impl CubeUniverseDefinition {
    pub fn scenario(kind: CubeSceneKind) -> Self {
        let cosmic = matches!(
            kind,
            CubeSceneKind::CosmicSolid | CubeSceneKind::CosmicFractal
        );
        let fractal = matches!(
            kind,
            CubeSceneKind::CosmicFractal | CubeSceneKind::OrdinaryFractal
        );
        let root_scale = PocScale::new(if cosmic { 35 } else { 0 });
        let detail_scale = PocScale::new(if cosmic {
            0
        } else if fractal {
            -35
        } else {
            0
        });
        let root_id = PhenomenonId::new(1);
        let scales = (detail_scale.label()..=root_scale.label())
            .rev()
            .map(|label| CubeScaleDefinition {
                scale: PocScale::new(label),
                parent: (label < root_scale.label()).then(|| PocScale::new(label + 1)),
            })
            .collect::<Vec<_>>();
        let mut realizations = Vec::new();
        let part_of = Vec::new();
        let mut spatial_chart_mappings = Vec::new();
        let mut next_realization_id = 1;
        let generation = CubeGenerationConfig {
            current_scale: detail_scale,
            generation_depth: if fractal {
                (root_scale.label() - detail_scale.label()) as usize
            } else {
                0
            },
            continuation_face: 0,
            child_half_extent_ratio: 0.2,
            work_budget_per_step: 1,
            max_frontier: 1,
        };

        // The root has one scale-local manifestation along the complete
        // coarser-to-current ancestry. These links carry pass-through context;
        // recursive detail is generated separately from a bounded frontier.
        let active_scales = scales
            .iter()
            .filter(|entry| entry.scale.label() >= detail_scale.label())
            .collect::<Vec<_>>();
        for scale in &active_scales {
            let label = scale.scale.label();
            let root_half_extent = if cosmic && scale.scale == root_scale {
                1.0
            } else if cosmic {
                0.5
            } else {
                1.0
            };
            realizations.push(CubeRealizationDefinition {
                id: RealizationId::new(next_realization_id),
                phenomenon: root_id,
                scale: scale.scale,
                name: if scale.scale == root_scale {
                    if cosmic { "Cosmic cube" } else { "Cube" }.into()
                } else {
                    format!("Cube pass-through · S{label}")
                },
                procedure: procedure(
                    root_id,
                    format!("root-s{label}"),
                    [0.0; 3],
                    [root_half_extent; 3],
                ),
            });
            next_realization_id += 1;
        }

        for pair in active_scales.windows(2) {
            let coarser = pair[0].scale;
            let finer = pair[1].scale;
            let source = realizations
                .iter()
                .find(|item| item.phenomenon == root_id && item.scale == finer)
                .expect("root pass-through realization exists at each finer scale")
                .id;
            let target = realizations
                .iter()
                .find(|item| item.phenomenon == root_id && item.scale == coarser)
                .expect("root pass-through realization exists at each coarser scale")
                .id;
            let finer_half_extent = if cosmic { 0.5 } else { 1.0 };
            let local_to_parent = 10_f64.powi(finer.label() - coarser.label()) * finer_half_extent;
            spatial_chart_mappings.push(CubeSpatialChartMapping {
                source,
                target,
                source_region_in_target: ScaleRegion {
                    center_in_target: [0.0; 3],
                    half_extent_in_target: [local_to_parent; 3],
                    basis_in_target: identity_basis(),
                },
            });
        }

        Self {
            kind,
            scales,
            realizations,
            part_of,
            spatial_chart_mappings,
            generation,
        }
    }

    pub fn name(&self) -> &'static str {
        match self.kind {
            CubeSceneKind::CosmicSolid => "Cosmic solid cube",
            CubeSceneKind::CosmicFractal => "Cosmic fractal cube",
            CubeSceneKind::OrdinarySolid => "Ordinary solid cube",
            CubeSceneKind::OrdinaryFractal => "Ordinary fractal cube",
        }
    }

    /// The content-authored geometric recipe for one generation. The runtime
    /// supplies scale conversion and stable identity, then materializes these
    /// six local child procedures.
    pub fn face_children(&self, parent_half_extent: [f64; 3]) -> Vec<CubeFaceChild> {
        let directions = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ];
        directions
            .into_iter()
            .enumerate()
            .map(|(face, direction)| CubeFaceChild {
                face: face as u8,
                direction,
                half_extent: parent_half_extent
                    .map(|extent| extent * self.generation.child_half_extent_ratio),
            })
            .collect()
    }

    pub fn description(&self) -> &'static str {
        match self.kind {
            CubeSceneKind::CosmicSolid => {
                "A coarse cosmic cube with one bounded, scale-linked S0 region."
            }
            CubeSceneKind::CosmicFractal => {
                "A bounded recursive cube-face proof within the S35 through S0 ancestry."
            }
            CubeSceneKind::OrdinarySolid => "One metre-scale cube with no dynamics.",
            CubeSceneKind::OrdinaryFractal => {
                "A bounded recursive cube-face proof within the S0 through S-35 ancestry."
            }
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !self
            .scales
            .iter()
            .any(|entry| entry.scale == self.generation.current_scale)
        {
            return Err("generation current scale is not in the ancestry");
        }
        if self.generation.generation_depth > 0 {
            if self.generation.work_budget_per_step == 0
                || self.generation.max_frontier == 0
                || self.generation.continuation_face >= 6
                || !self.generation.child_half_extent_ratio.is_finite()
                || self.generation.child_half_extent_ratio <= 0.0
                || self.generation.child_half_extent_ratio >= 1.0
            {
                return Err("invalid recursive generation budget");
            }
            let generation_depth = i32::try_from(self.generation.generation_depth)
                .map_err(|_| "generation depth is outside the Scale label range")?;
            let start_scale = self
                .generation
                .current_scale
                .label()
                .checked_add(generation_depth)
                .ok_or("generation depth is outside the Scale label range")?;
            if self.scales.iter().map(|entry| entry.scale.label()).max() != Some(start_scale) {
                return Err("generation depth must span from the coarsest scale to the floor");
            }
            if !self
                .scales
                .iter()
                .any(|entry| entry.scale.label() == start_scale)
            {
                return Err("generation proof depth exceeds the scale ancestry");
            }
            if !self
                .realizations
                .iter()
                .any(|realization| realization.scale.label() == start_scale)
            {
                return Err("generation proof has no starting realization");
            }
            for label in self.generation.current_scale.label()..=start_scale {
                let Some(scale) = self
                    .scales
                    .iter()
                    .find(|entry| entry.scale.label() == label)
                else {
                    return Err("recursive generation requires every adjacent scale");
                };
                let expected_parent = (label < start_scale).then_some(PocScale::new(label + 1));
                if scale.parent != expected_parent {
                    return Err("recursive generation scales must form one adjacent ancestry");
                }
            }
            if self
                .face_children([1.0; 3])
                .iter()
                .enumerate()
                .any(|(face, child)| {
                    child.face as usize != face
                        || child
                            .direction
                            .iter()
                            .filter(|value| **value != 0.0)
                            .count()
                            != 1
                        || child
                            .direction
                            .iter()
                            .any(|value| !value.is_finite() || value.abs() > 1.0)
                })
            {
                return Err("cube generation rule has invalid face directions");
            }
        }
        let mut keys = std::collections::BTreeSet::new();
        for scale in &self.scales {
            if !keys.insert(scale.scale) {
                return Err("duplicate scale domain");
            }
            if let Some(parent) = scale.parent {
                if parent.label() <= scale.scale.label() {
                    return Err("a scale parent must be coarser than its child");
                }
                if !self
                    .scales
                    .iter()
                    .any(|candidate| candidate.scale == parent)
                {
                    return Err("missing scale ancestor");
                }
            }
        }
        let mut realization_keys = std::collections::BTreeSet::new();
        let mut realization_ids = std::collections::BTreeSet::new();
        for item in &self.realizations {
            if !self.scales.iter().any(|scale| scale.scale == item.scale)
                || item.scale.label() < self.generation.current_scale.label()
                || !item.procedure.is_valid()
                || item.procedure.phenomenon_id != item.phenomenon
                || !realization_ids.insert(item.id)
                || !realization_keys.insert(item.id)
            {
                return Err("invalid or duplicate scale-local manifestation");
            }
        }
        for relation in &self.part_of {
            if !self.realizations.iter().any(|item| {
                item.phenomenon == relation.source && item.scale == relation.source_scale
            }) || !self.realizations.iter().any(|item| {
                item.phenomenon == relation.target && item.scale == relation.target_scale
            }) {
                return Err("logical relation refers to a missing realization");
            }
        }
        for mapping in &self.spatial_chart_mappings {
            let source = self
                .realizations
                .iter()
                .find(|realization| realization.id == mapping.source);
            let target = self
                .realizations
                .iter()
                .find(|realization| realization.id == mapping.target);
            if mapping.source == mapping.target
                || !realization_ids.contains(&mapping.source)
                || !realization_ids.contains(&mapping.target)
                || source.zip(target).is_none_or(|(source, target)| {
                    self.scales
                        .iter()
                        .find(|scale| scale.scale == source.scale)
                        .and_then(|scale| scale.parent)
                        != Some(target.scale)
                })
                || mapping
                    .source_region_in_target
                    .center_in_target
                    .iter()
                    .any(|value| !value.is_finite())
                || mapping
                    .source_region_in_target
                    .half_extent_in_target
                    .iter()
                    .any(|value| !value.is_finite() || *value <= 0.0)
                || mapping
                    .source_region_in_target
                    .basis_in_target
                    .iter()
                    .flatten()
                    .any(|value| !value.is_finite())
                || basis_determinant(mapping.source_region_in_target.basis_in_target).abs()
                    <= f64::MIN_POSITIVE
            {
                return Err("invalid scale-local realization mapping");
            }
        }
        Ok(())
    }
}

fn basis_determinant([[a, b, c], [d, e, f], [g, h, i]]: [[f64; 3]; 3]) -> f64 {
    a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
}

const fn identity_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

fn procedure(
    phenomenon_id: PhenomenonId,
    id: impl Into<String>,
    center: [f64; 3],
    half_extent: [f64; 3],
) -> BoxProcedure {
    BoxProcedure {
        id: id.into(),
        phenomenon_id,
        center,
        half_extent,
    }
}
