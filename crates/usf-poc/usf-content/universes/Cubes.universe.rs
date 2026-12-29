use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::universes::poc::PocScale;
use usf_core::PhenomenonId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CubeSceneKind {
    CosmicSolid,
    CosmicFractal,
    OrdinarySolid,
    OrdinaryFractal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CubeRelationKind {
    Refines,
    PartOf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeScaleDefinition {
    pub scale: PocScale,
    pub parent: Option<PocScale>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeManifestationDefinition {
    pub scale: PocScale,
    pub name: String,
    pub procedure: BoxProcedure,
}

/// A bounded region is expressed in the target (coarser) chart. This remains
/// a content mapping; it is not a global coordinate conversion or mesh LOD.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRegion {
    pub center_in_target: [f64; 3],
    pub half_extent_in_target: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubePhenomenonRelation {
    pub kind: CubeRelationKind,
    pub source: PhenomenonId,
    pub target: PhenomenonId,
    pub source_scale: PocScale,
    pub target_scale: PocScale,
    pub source_region_in_target: Option<ScaleRegion>,
}

/// One small geometric Universe Definition. Content chooses identities,
/// scale ancestry, local manifestations, and relation meanings.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeUniverseDefinition {
    pub kind: CubeSceneKind,
    pub scales: Vec<CubeScaleDefinition>,
    pub manifestations: Vec<CubeManifestationDefinition>,
    pub relations: Vec<CubePhenomenonRelation>,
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
        let mut manifestations = Vec::new();
        let mut relations = Vec::new();

        if fractal {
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
                let child_center = root_half_extent + child_half_extent;
                manifestations.push(CubeManifestationDefinition {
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
                    manifestations.push(CubeManifestationDefinition {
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
                        source_region_in_target: None,
                    });
                }
            }

            for pair in scales.windows(2) {
                let finer = pair[1].scale;
                let coarser = pair[0].scale;
                let finer_half_extent = if cosmic { 0.5 } else { 1.0 };
                let local_to_parent =
                    10_f64.powi(finer.label() - coarser.label()) * finer_half_extent;
                relations.push(CubePhenomenonRelation {
                    kind: CubeRelationKind::Refines,
                    source: root_id,
                    target: root_id,
                    source_scale: finer,
                    target_scale: coarser,
                    source_region_in_target: Some(ScaleRegion {
                        center_in_target: [0.0; 3],
                        half_extent_in_target: [local_to_parent; 3],
                    }),
                });
            }
        } else {
            manifestations.push(CubeManifestationDefinition {
                scale: root_scale,
                name: if cosmic { "Cosmic cube" } else { "Cube" }.into(),
                procedure: procedure(root_id, "root-coarse", [0.0; 3], [1.0; 3]),
            });
        }

        if cosmic && !fractal {
            manifestations.push(CubeManifestationDefinition {
                scale: detail_scale,
                name: "Bounded S0 region".into(),
                procedure: procedure(root_id, "root-detail", [0.0; 3], [0.5; 3]),
            });
            relations.push(CubePhenomenonRelation {
                kind: CubeRelationKind::Refines,
                source: root_id,
                target: root_id,
                source_scale: detail_scale,
                target_scale: root_scale,
                source_region_in_target: Some(ScaleRegion {
                    center_in_target: [0.0; 3],
                    half_extent_in_target: [5.0e-36; 3],
                }),
            });
        }

        Self {
            kind,
            scales,
            manifestations,
            relations,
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
        let mut manifestation_keys = std::collections::BTreeSet::new();
        for item in &self.manifestations {
            if !self.scales.iter().any(|scale| scale.scale == item.scale)
                || !item.procedure.is_valid()
                || !manifestation_keys.insert((item.procedure.phenomenon_id, item.scale))
            {
                return Err("invalid or duplicate scale-local manifestation");
            }
        }
        for relation in &self.relations {
            if !manifestation_keys.contains(&(relation.source, relation.source_scale))
                || !manifestation_keys.contains(&(relation.target, relation.target_scale))
            {
                return Err("relation refers to a missing scale-local manifestation");
            }
            if relation.kind == CubeRelationKind::Refines
                && relation.source_region_in_target.is_none()
            {
                return Err("a scale refinement requires a bounded target-chart region");
            }
        }
        Ok(())
    }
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
