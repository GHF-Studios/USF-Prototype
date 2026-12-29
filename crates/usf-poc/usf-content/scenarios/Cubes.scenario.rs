use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::geometry::cube_relations::{
    CubeChartDefinition, CubePhenomenonRelation, CubePhenomenonRelationKind,
    CubeSpatialChartMapping, ScaleRegion,
};
use crate::usf_content::kernels::cube_face_generation::CubeFaceGenerationKernel;
use crate::usf_content::scales::{PocScale, PocScaleDomain, ScaleSpacetime};
use usf_core::{PhenomenonId, RealizationId, SpatialChartId, definition::DefinitionInventory};

#[path = "../geometry/CubeContent.validation.rs"]
mod validation;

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
            Self::CosmicSolid
            | Self::CosmicFractal
            | Self::OrdinarySolid
            | Self::OrdinaryFractal => Some("0"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CubeRealizationDefinition {
    pub id: RealizationId,
    pub phenomenon: PhenomenonId,
    pub chart_id: SpatialChartId,
    pub scale: PocScale,
    pub name: String,
    pub procedure: BoxProcedure,
}

/// Authored geometry for the POC Universe. Shared scale ancestry belongs to
/// `PocContent`; this bucket contains only geometry and its domain rules.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeContent {
    pub kind: CubeSceneKind,
    pub charts: Vec<CubeChartDefinition>,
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
    /// Domain mechanism that derives demanded child regions. `None` means
    /// this scenario has no recursive face-generation behavior.
    pub kernel: Option<CubeFaceGenerationKernel>,
    /// Parent chunks considered during one view-service pass. This does not
    /// participate in or alter the simulation step schedule.
    pub work_budget_per_view_pass: usize,
    /// Maximum generated realizations materialized during this run. This is a
    /// total generation ceiling, not an eviction-based residency limit.
    pub max_generated_realizations: usize,
}

impl CubeContent {
    pub fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![crate::usf_content::phenomena::cube::definition()],
            fields: vec![crate::usf_content::fields::boxes::BoxField::definition()],
            kernels: self
                .generation
                .kernel
                .map(|_| CubeFaceGenerationKernel::definition())
                .into_iter()
                .collect(),
            classifiers: vec![crate::usf_content::classifiers::boxes::BoxClassifier::definition()],
            semantic_states: vec![
                crate::usf_content::semantic_states::solid_geometry::definition(),
            ],
        }
    }

    pub fn scenario(kind: CubeSceneKind) -> (Vec<PocScaleDomain>, Self) {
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
        let mut charts = Vec::new();
        let mut phenomenon_relations = Vec::new();
        let mut spatial_chart_mappings = Vec::new();
        let mut next_realization_id = 1;
        let mut next_chart_id = 1;
        let active_scales = scales
            .iter()
            .filter(|entry| entry.scale.label() >= detail_scale.label())
            .collect::<Vec<_>>();
        for scale in &active_scales {
            let chart = SpatialChartId::new(next_chart_id);
            charts.push(CubeChartDefinition {
                id: chart,
                scale: scale.scale,
                name: format!("Scale chart · S{}", scale.scale.label()),
                local_center: [0.0; 3],
                local_half_extent: [1.0; 3],
            });
            next_chart_id += 1;
        }
        let chart_at_scale = |scale: PocScale| {
            charts
                .iter()
                .find(|chart| chart.scale == scale)
                .expect("each declared scale has a chart")
                .id
        };
        let root_realization_scales = if kind == CubeSceneKind::CosmicSolid {
            vec![root_scale, detail_scale]
        } else {
            vec![root_scale]
        };
        for scale in root_realization_scales {
            let realization = RealizationId::new(next_realization_id);
            let chart = chart_at_scale(scale);
            realizations.push(CubeRealizationDefinition {
                id: realization,
                phenomenon: root_id,
                chart_id: chart,
                scale,
                name: if scale == root_scale {
                    if cosmic { "Cosmic cube" } else { "Cube" }.into()
                } else {
                    format!("Bounded cube region · S{}", scale.label())
                },
                procedure: procedure(
                    root_id,
                    chart,
                    format!("root-s{}", scale.label()),
                    [0.0; 3],
                    [1.0; 3],
                ),
            });
            next_realization_id += 1;
        }

        for pair in active_scales.windows(2) {
            let coarser = pair[0].scale;
            let finer = pair[1].scale;
            let local_units_in_parent = 10_f64.powi(finer.label() - coarser.label());
            spatial_chart_mappings.push(CubeSpatialChartMapping {
                source: chart_at_scale(finer),
                target: chart_at_scale(coarser),
                source_units_in_target: local_units_in_parent,
                source_region_in_target: ScaleRegion {
                    center_in_target: [0.0; 3],
                    half_extent_in_target: [local_units_in_parent; 3],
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
            kernel: fractal.then_some(CubeFaceGenerationKernel {
                child_half_extent_ratio: 0.2,
            }),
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
                .expect("ordinary cube root exists at its authored scale")
                .clone();
            let child_half = root.procedure.half_extent.map(|extent| extent * 0.5);
            for octant in 0..8_u64 {
                let phenomenon = PhenomenonId::new(2 + octant);
                let realization = RealizationId::new(next_realization_id);
                let chart = SpatialChartId::new(next_chart_id);
                next_realization_id += 1;
                next_chart_id += 1;
                charts.push(CubeChartDefinition {
                    id: chart,
                    scale: detail_scale,
                    name: format!("Cube chart · partition {}", octant + 1),
                    local_center: [0.0; 3],
                    local_half_extent: child_half,
                });
                let center_in_root = std::array::from_fn(|axis| {
                    let sign = if octant & (1 << axis) == 0 { -1.0 } else { 1.0 };
                    root.procedure.center[axis] + sign * child_half[axis]
                });
                let child = CubeRealizationDefinition {
                    id: realization,
                    phenomenon,
                    chart_id: chart,
                    scale: detail_scale,
                    name: format!("Cube partition · region {}", octant + 1),
                    procedure: procedure(
                        phenomenon,
                        chart,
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
                    source: chart,
                    target: root.chart_id,
                    source_units_in_target: 1.0,
                    source_region_in_target: ScaleRegion {
                        center_in_target: center_in_root,
                        half_extent_in_target: child_half,
                        basis_in_target: identity_basis(),
                    },
                });
                realizations.push(child);
            }
        }

        (
            scales,
            Self {
                kind,
                charts,
                realizations,
                phenomenon_relations,
                spatial_chart_mappings,
                generation,
            },
        )
    }

    pub fn name(&self) -> &'static str {
        self.kind.name()
    }

    pub fn description(&self) -> &'static str {
        self.kind.description()
    }
}

const fn identity_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

fn procedure(
    phenomenon_id: PhenomenonId,
    chart_id: SpatialChartId,
    id: impl Into<String>,
    center: [f64; 3],
    half_extent: [f64; 3],
) -> BoxProcedure {
    BoxProcedure {
        id: id.into(),
        phenomenon_id,
        chart_id,
        center,
        half_extent,
    }
}
