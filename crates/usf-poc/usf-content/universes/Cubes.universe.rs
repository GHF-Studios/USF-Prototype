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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CubeRelationKind {
    PartOf,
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
pub struct CubeRealizationMapping {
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
pub struct CubePhenomenonRelation {
    pub kind: CubeRelationKind,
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
    pub relations: Vec<CubePhenomenonRelation>,
    pub realization_mappings: Vec<CubeRealizationMapping>,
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
        let mut relations = Vec::new();
        let mut realization_mappings = Vec::new();
        let mut next_realization_id = 1;

        if fractal || cosmic {
            let child_half_extent = 0.1;
            let mut next_child_id = 2;

            for scale in &scales {
                let label = scale.scale.label();
                let root_half_extent = if cosmic && scale.scale == root_scale {
                    1.0
                } else if cosmic {
                    0.5
                } else {
                    1.0
                };
                let root_realization = RealizationId::new(next_realization_id);
                next_realization_id += 1;
                realizations.push(CubeRealizationDefinition {
                    id: root_realization,
                    phenomenon: root_id,
                    scale: scale.scale,
                    name: if scale.scale == root_scale {
                        if cosmic { "Cosmic cube" } else { "Cube" }.into()
                    } else {
                        format!("Cube refinement · S{label}")
                    },
                    procedure: procedure(
                        root_id,
                        format!("root-s{label}"),
                        [0.0; 3],
                        [root_half_extent; 3],
                    ),
                });

                if fractal {
                    let child_center = root_half_extent + child_half_extent;
                    for (index, offset) in [
                        [child_center, 0.0, 0.0],
                        [-child_center, 0.0, 0.0],
                        [0.0, child_center, 0.0],
                        [0.0, -child_center, 0.0],
                        [0.0, 0.0, child_center],
                        [0.0, 0.0, -child_center],
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let id = PhenomenonId::new(next_child_id);
                        next_child_id += 1;
                        let realization = RealizationId::new(next_realization_id);
                        next_realization_id += 1;
                        realizations.push(CubeRealizationDefinition {
                            id: realization,
                            phenomenon: id,
                            scale: scale.scale,
                            name: format!("S{label} attached cube {}", index + 1),
                            procedure: procedure(
                                id,
                                format!("attached-s{label}-{index}"),
                                offset,
                                [child_half_extent; 3],
                            ),
                        });
                        relations.push(CubePhenomenonRelation {
                            kind: CubeRelationKind::PartOf,
                            source: id,
                            target: root_id,
                            source_scale: scale.scale,
                            target_scale: scale.scale,
                        });
                    }
                }
            }

            for pair in scales.windows(2) {
                let finer = pair[1].scale;
                let coarser = pair[0].scale;
                let source = realizations
                    .iter()
                    .find(|item| item.phenomenon == root_id && item.scale == finer)
                    .expect("root realization exists at each finer scale")
                    .id;
                let target = realizations
                    .iter()
                    .find(|item| item.phenomenon == root_id && item.scale == coarser)
                    .expect("root realization exists at each coarser scale")
                    .id;
                let finer_half_extent = if cosmic { 0.5 } else { 1.0 };
                let local_to_parent =
                    10_f64.powi(finer.label() - coarser.label()) * finer_half_extent;
                realization_mappings.push(CubeRealizationMapping {
                    source,
                    target,
                    source_region_in_target: ScaleRegion {
                        center_in_target: [0.0; 3],
                        half_extent_in_target: [local_to_parent; 3],
                        basis_in_target: identity_basis(),
                    },
                });
            }
        } else {
            realizations.push(CubeRealizationDefinition {
                id: RealizationId::new(next_realization_id),
                phenomenon: root_id,
                scale: root_scale,
                name: if cosmic { "Cosmic cube" } else { "Cube" }.into(),
                procedure: procedure(root_id, "root-coarse", [0.0; 3], [1.0; 3]),
            });
        }

        Self {
            kind,
            scales,
            realizations,
            relations,
            realization_mappings,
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

    pub fn description(&self) -> &'static str {
        match self.kind {
            CubeSceneKind::CosmicSolid => {
                "A coarse cosmic cube with one bounded, scale-linked S0 region."
            }
            CubeSceneKind::CosmicFractal => {
                "A 36-scale recursive cube pattern from S35 through S0."
            }
            CubeSceneKind::OrdinarySolid => "One metre-scale cube with no dynamics.",
            CubeSceneKind::OrdinaryFractal => {
                "A 36-scale recursive cube pattern from S0 through S-35."
            }
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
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
                || !item.procedure.is_valid()
                || item.procedure.phenomenon_id != item.phenomenon
                || !realization_ids.insert(item.id)
                || !realization_keys.insert(item.id)
            {
                return Err("invalid or duplicate scale-local manifestation");
            }
        }
        for relation in &self.relations {
            if !self.realizations.iter().any(|item| {
                item.phenomenon == relation.source && item.scale == relation.source_scale
            }) || !self.realizations.iter().any(|item| {
                item.phenomenon == relation.target && item.scale == relation.target_scale
            }) {
                return Err("logical relation refers to a missing realization");
            }
        }
        for mapping in &self.realization_mappings {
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
                    source.phenomenon != target.phenomenon
                        || self
                            .scales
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
