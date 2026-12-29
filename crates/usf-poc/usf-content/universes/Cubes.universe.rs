use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::universes::poc::{PocScale, PocScaleDomain, ScaleSpacetime};
use usf_core::{runtime::ViewDemand, PhenomenonId, RealizationId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CubeSceneKind {
    CosmicSolid,
    CosmicFractal,
    OrdinarySolid,
    OrdinaryFractal,
}

impl CubeSceneKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::CosmicSolid => "Cosmic solid cube",
            Self::CosmicFractal => "Cosmic fractal cube",
            Self::OrdinarySolid => "Ordinary solid cube",
            Self::OrdinaryFractal => "Ordinary fractal cube",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::CosmicSolid => "A coarse cosmic cube with one bounded, scale-linked S0 region.",
            Self::CosmicFractal => {
                "A bounded recursive cube-face proof across the full S35 through S-35 ancestry."
            }
            Self::OrdinarySolid => {
                "A metre-scale cube divided into eight intrinsic cube Phenomena."
            }
            Self::OrdinaryFractal => {
                "A recursive cube-face proof beginning at S0 inside S+35 through S-35 ancestry."
            }
        }
    }

    pub const fn initial_scale(self) -> Option<&'static str> {
        match self {
            Self::CosmicSolid | Self::CosmicFractal => Some("0"),
            Self::OrdinarySolid | Self::OrdinaryFractal => None,
        }
    }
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

/// A bounded region is authored in the target (coarser) chart. Its half-extents
/// use target-chart units along the source chart's local axes; `basis_in_target`
/// maps those axes into the target. This is content mapping, not global
/// coordinate conversion or mesh LOD.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRegion {
    pub center_in_target: [f64; 3],
    pub half_extent_in_target: [f64; 3],
    /// Orientation basis of the source chart expressed in the target chart.
    pub basis_in_target: [[f64; 3]; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CubePhenomenonRelationKind {
    /// The source is an intrinsic bounded constituent region of the target.
    /// Multiple such relations may form a partition; one relation alone does
    /// not claim exhaustive coverage of the target.
    PartOf,
    /// The source is physically attached to the target, but does not partition it.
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

/// One small geometric Universe Definition. Content chooses identities,
/// scale ancestry, local realizations, and relation meanings.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeUniverseDefinition {
    pub kind: CubeSceneKind,
    pub scales: Vec<PocScaleDomain>,
    pub realizations: Vec<CubeRealizationDefinition>,
    pub phenomenon_relations: Vec<CubePhenomenonRelation>,
    pub spatial_chart_mappings: Vec<CubeSpatialChartMapping>,
    pub generation: CubeGenerationConfig,
}

/// Bounded, content-authored recursive generation for the cube proof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeGenerationConfig {
    /// Authored realization from which recursive branches may begin.
    pub root_realization: RealizationId,
    /// Finest scale this content's generation rule may materialize.
    pub generation_floor: PocScale,
    /// Number of adjacent-scale child generations from `root_realization`.
    pub generation_depth: usize,
    /// Child half-extent as a fraction of its parent's local half-extent.
    pub child_half_extent_ratio: f64,
    /// Parent chunks considered during one view-service pass. This does not
    /// participate in or alter the simulation step schedule.
    pub work_budget_per_view_pass: usize,
    /// Maximum generated realizations held resident at once. Unloaded branches
    /// remain eligible and may be reconstructed from their parent recipe.
    pub max_generated_realizations: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeGenerationChild {
    /// Stable content key used with the parent path to derive child identity.
    pub key: u8,
    pub local_center: [f64; 3],
    pub local_half_extent: [f64; 3],
    pub region_in_parent: ScaleRegion,
    pub relation: CubePhenomenonRelationKind,
}

impl CubeGenerationChild {
    pub fn is_valid(self) -> bool {
        self.local_center.iter().all(|value| value.is_finite())
            && self
                .local_half_extent
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self
                .region_in_parent
                .center_in_target
                .iter()
                .all(|value| value.is_finite())
            && self
                .region_in_parent
                .half_extent_in_target
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && basis_is_orthonormal(self.region_in_parent.basis_in_target)
    }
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
        let detail_scale = PocScale::new(if fractal { -35 } else { 0 });
        // The ordinary fractal begins its procedural detail at Scale 0 while
        // retaining the required coarser pass-through ancestry above it.
        let coarsest_scale = PocScale::new(if kind == CubeSceneKind::OrdinaryFractal {
            35
        } else {
            root_scale.label()
        });
        let root_id = PhenomenonId::new(1);
        let scales = (detail_scale.label()..=coarsest_scale.label())
            .rev()
            .map(|label| PocScaleDomain {
                scale: PocScale::new(label),
                parent: (label < coarsest_scale.label()).then(|| PocScale::new(label + 1)),
                spacetime: ScaleSpacetime {
                    spatial_unit: 10.0_f64.powi(label),
                    spatial_unit_name: "m",
                    time_unit_name: "s",
                    ..ScaleSpacetime::IDENTITY
                },
            })
            .collect::<Vec<_>>();
        let mut realizations = Vec::new();
        let mut phenomenon_relations = Vec::new();
        let mut spatial_chart_mappings = Vec::new();
        let mut next_realization_id = 1;
        // The root has one scale-local manifestation along the complete
        // coarser-to-current ancestry. These links carry pass-through context;
        // recursive detail is generated separately from the authored scales.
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

        let generation_root = realizations
            .iter()
            .find(|item| item.phenomenon == root_id && item.scale == root_scale)
            .expect("cube generation entry is authored at its chosen scale");
        let generation = CubeGenerationConfig {
            root_realization: generation_root.id,
            generation_floor: detail_scale,
            generation_depth: if fractal {
                (root_scale.label() - detail_scale.label()) as usize
            } else {
                0
            },
            child_half_extent_ratio: 0.2,
            work_budget_per_view_pass: 4,
            max_generated_realizations: 4096,
        };

        // The ordinary solid proof is a genuine eight-piece partition. Each
        // smaller Phenomenon is an intrinsic cube region, not an attachment
        // or a presentation-only detail.
        if kind == CubeSceneKind::OrdinarySolid {
            let root = realizations
                .iter()
                .find(|item| item.phenomenon == root_id && item.scale == detail_scale)
                .expect("ordinary cube root exists at its active scale")
                .clone();
            let child_half = root.procedure.half_extent.map(|extent| extent * 0.5);
            for octant in 0..8_u64 {
                let phenomenon = PhenomenonId::new(2 + octant);
                let realization = RealizationId::new(next_realization_id);
                next_realization_id += 1;
                let center_in_root = std::array::from_fn(|axis| {
                    let sign = if octant & (1 << axis) == 0 { -1.0 } else { 1.0 };
                    root.procedure.center[axis] + sign * child_half[axis]
                });
                let child = CubeRealizationDefinition {
                    id: realization,
                    phenomenon,
                    scale: detail_scale,
                    name: format!("Cube partition · region {}", octant + 1),
                    procedure: procedure(
                        phenomenon,
                        format!("partition-{}", octant + 1),
                        [0.0; 3],
                        child_half,
                    ),
                };
                phenomenon_relations.push(CubePhenomenonRelation {
                    kind: CubePhenomenonRelationKind::PartOf,
                    source: phenomenon,
                    target: root_id,
                    source_realization: realization,
                    target_realization: root.id,
                    source_scale: detail_scale,
                    target_scale: detail_scale,
                });
                spatial_chart_mappings.push(CubeSpatialChartMapping {
                    source: realization,
                    target: root.id,
                    source_region_in_target: ScaleRegion {
                        center_in_target: center_in_root,
                        half_extent_in_target: child_half,
                        basis_in_target: identity_basis(),
                    },
                });
                realizations.push(child);
            }
        }

        Self {
            kind,
            scales,
            realizations,
            phenomenon_relations,
            spatial_chart_mappings,
            generation,
        }
    }

    pub fn name(&self) -> &'static str {
        self.kind.name()
    }

    /// The content-authored geometric recipe for one generation. Each result
    /// specifies its local geometry, parent-chart region, and relation; the
    /// runtime only assigns stable identities and materializes it.
    pub fn face_children(
        &self,
        parent_center: [f64; 3],
        parent_half_extent: [f64; 3],
        child_units_in_parent: f64,
    ) -> Vec<CubeGenerationChild> {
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
            .map(|(key, direction)| {
                let local_half_extent = parent_half_extent
                    .map(|extent| extent * self.generation.child_half_extent_ratio);
                let mapped_half_extent =
                    local_half_extent.map(|extent| extent * child_units_in_parent);
                let axis = direction.iter().position(|value| *value != 0.0).unwrap();
                let mut center_in_parent = parent_center;
                center_in_parent[axis] +=
                    direction[axis] * (parent_half_extent[axis] + mapped_half_extent[axis]);
                CubeGenerationChild {
                    key: key as u8,
                    local_center: [0.0; 3],
                    local_half_extent,
                    region_in_parent: ScaleRegion {
                        center_in_target: center_in_parent,
                        half_extent_in_target: mapped_half_extent,
                        basis_in_target: identity_basis(),
                    },
                    relation: CubePhenomenonRelationKind::AttachedTo,
                }
            })
            .collect()
    }

    /// Cube-content residency rule: a bounded child region is wanted when its
    /// box intersects the supplied view volume. The frustum is input data;
    /// this content definition chooses how its cube regions use that data.
    pub fn region_is_demanded(
        &self,
        demand: &ViewDemand,
        center: [f64; 3],
        half_extent: [f64; 3],
    ) -> bool {
        demand.planes.iter().all(|plane| {
            let distance =
                plane[0] * center[0] + plane[1] * center[1] + plane[2] * center[2] + plane[3];
            let support = plane[0].abs() * half_extent[0]
                + plane[1].abs() * half_extent[1]
                + plane[2].abs() * half_extent[2];
            distance + support >= 0.0
        })
    }

    pub fn description(&self) -> &'static str {
        self.kind.description()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !self
            .scales
            .iter()
            .any(|entry| entry.scale == self.generation.generation_floor)
        {
            return Err("generation floor is not in the scale ancestry");
        }
        if self.generation.generation_depth > 0 {
            if self.generation.work_budget_per_view_pass == 0
                || self.generation.max_generated_realizations == 0
                || !self.generation.child_half_extent_ratio.is_finite()
                || self.generation.child_half_extent_ratio <= 0.0
                || self.generation.child_half_extent_ratio >= 1.0
            {
                return Err("invalid recursive generation bounds");
            }
            let generation_depth = i32::try_from(self.generation.generation_depth)
                .map_err(|_| "generation depth is outside the Scale label range")?;
            let start_scale = self
                .generation
                .generation_floor
                .label()
                .checked_add(generation_depth)
                .ok_or("generation depth is outside the Scale label range")?;
            let Some(root) = self
                .realizations
                .iter()
                .find(|realization| realization.id == self.generation.root_realization)
                .filter(|realization| realization.scale.label() == start_scale)
            else {
                return Err("generation entry has no realization at its declared scale");
            };
            let coarsest_scale = self
                .scales
                .iter()
                .map(|entry| entry.scale.label())
                .max()
                .ok_or("Universe has no scale domains")?;
            let finest_scale = self
                .scales
                .iter()
                .map(|entry| entry.scale.label())
                .min()
                .ok_or("Universe has no scale domains")?;
            for label in start_scale..coarsest_scale {
                let Some(finer) = self.realizations.iter().find(|realization| {
                    realization.phenomenon == root.phenomenon && realization.scale.label() == label
                }) else {
                    return Err("generation root is missing a pass-through ancestor realization");
                };
                let Some(coarser) = self.realizations.iter().find(|realization| {
                    realization.phenomenon == root.phenomenon
                        && realization.scale.label() == label + 1
                }) else {
                    return Err("generation root is missing a pass-through ancestor realization");
                };
                if !self
                    .spatial_chart_mappings
                    .iter()
                    .any(|mapping| mapping.source == finer.id && mapping.target == coarser.id)
                {
                    return Err("generation root pass-through ancestry is missing a chart mapping");
                }
            }
            for label in finest_scale..coarsest_scale {
                let Some(scale) = self
                    .scales
                    .iter()
                    .find(|entry| entry.scale.label() == label)
                else {
                    return Err("recursive generation requires every adjacent scale");
                };
                let expected_parent = (label < coarsest_scale).then_some(PocScale::new(label + 1));
                if scale.parent != expected_parent {
                    return Err("recursive generation scales must form one adjacent ancestry");
                }
            }
            let children = self.face_children([0.0; 3], [1.0; 3], 0.1);
            let mut child_keys = std::collections::BTreeSet::new();
            if children.is_empty()
                || children
                    .iter()
                    .any(|child| !child.is_valid() || !child_keys.insert(child.key))
            {
                return Err("cube generation rule has invalid or duplicate children");
            }
        }
        let mut keys = std::collections::BTreeSet::new();
        for scale in &self.scales {
            if !keys.insert(scale.scale) || !scale.spacetime.is_valid() {
                return Err("duplicate or invalid scale domain");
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
                || item.scale.label() < self.generation.generation_floor.label()
                || !item.procedure.is_valid()
                || item.procedure.phenomenon_id != item.phenomenon
                || !realization_ids.insert(item.id)
                || !realization_keys.insert(item.id)
            {
                return Err("invalid or duplicate scale-local manifestation");
            }
        }
        let mut relation_keys = std::collections::BTreeSet::new();
        for relation in &self.phenomenon_relations {
            let source = self
                .realizations
                .iter()
                .find(|item| item.id == relation.source_realization);
            let target = self
                .realizations
                .iter()
                .find(|item| item.id == relation.target_realization);
            if source.is_none_or(|item| {
                item.phenomenon != relation.source || item.scale != relation.source_scale
            }) || target.is_none_or(|item| {
                item.phenomenon != relation.target || item.scale != relation.target_scale
            }) || relation.source == relation.target
                || !relation_keys.insert((
                    relation.kind,
                    relation.source_realization,
                    relation.target_realization,
                ))
            {
                return Err("logical relation refers to a missing realization");
            }
        }
        let mut mapping_sources = std::collections::BTreeSet::new();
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
                    source.scale != target.scale
                        && self
                            .scales
                            .iter()
                            .find(|scale| scale.scale == source.scale)
                            .and_then(|scale| scale.parent)
                            != Some(target.scale)
                })
                || !mapping_sources.insert(mapping.source)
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
                || !basis_is_orthonormal(mapping.source_region_in_target.basis_in_target)
            {
                return Err("invalid scale-local realization mapping");
            }
        }
        for source in &mapping_sources {
            let mut cursor = *source;
            let mut visited = std::collections::BTreeSet::new();
            loop {
                if !visited.insert(cursor) {
                    return Err("spatial chart mappings must not contain a cycle");
                }
                let Some(mapping) = self
                    .spatial_chart_mappings
                    .iter()
                    .find(|mapping| mapping.source == cursor)
                else {
                    break;
                };
                cursor = mapping.target;
            }
        }
        for relation in self
            .phenomenon_relations
            .iter()
            .filter(|relation| relation.kind == CubePhenomenonRelationKind::PartOf)
        {
            let source = self
                .realizations
                .iter()
                .find(|item| item.id == relation.source_realization)
                .expect("relation realization was checked above");
            let target = self
                .realizations
                .iter()
                .find(|item| item.id == relation.target_realization)
                .expect("relation realization was checked above");
            let Some(mapping) = self
                .spatial_chart_mappings
                .iter()
                .find(|mapping| mapping.source == source.id && mapping.target == target.id)
            else {
                return Err("an intrinsic part needs a mapping into its whole");
            };
            if !region_is_contained_in_box(
                mapping.source_region_in_target,
                target.procedure.center,
                target.procedure.half_extent,
            ) {
                return Err("an intrinsic part must lie within its whole's region");
            }
        }
        Ok(())
    }
}

fn basis_determinant([[a, b, c], [d, e, f], [g, h, i]]: [[f64; 3]; 3]) -> f64 {
    a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
}

fn basis_is_orthonormal(basis: [[f64; 3]; 3]) -> bool {
    const TOLERANCE: f64 = 1.0e-9;
    (0..3).all(|left| {
        (0..3).all(|right| {
            let dot = (0..3)
                .map(|row| basis[row][left] * basis[row][right])
                .sum::<f64>();
            let expected = if left == right { 1.0 } else { 0.0 };
            (dot - expected).abs() <= TOLERANCE
        })
    })
}

pub fn region_is_contained_in_box(
    region: ScaleRegion,
    center: [f64; 3],
    half_extent: [f64; 3],
) -> bool {
    let tolerance = half_extent.iter().copied().fold(1.0_f64, f64::max) * 1.0e-9;
    (0..8).all(|corner| {
        let point = std::array::from_fn::<_, 3, _>(|axis| {
            region.center_in_target[axis]
                + (0..3)
                    .map(|source_axis| {
                        region.basis_in_target[axis][source_axis]
                            * region.half_extent_in_target[source_axis]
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
