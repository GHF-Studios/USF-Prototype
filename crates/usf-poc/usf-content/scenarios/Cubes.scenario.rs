use crate::usf_content::classifiers::boxes::BoxClassifier;
use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::kernels::cube_surface_partition::CubeSurfacePartitionKernel;
use crate::usf_content::scales::{PocScale, PocScaleDomain, ScaleSpacetime};
use crate::usf_content::universes::poc::{PocContent, PocUniverseDefinition, PocUniverseError};
use usf_core::{definition::DefinitionInventory, PhenomenonId, RealizationId, SpatialChartId};

#[derive(Clone, Debug, PartialEq)]
pub struct CubeRealizationDefinition {
    pub id: RealizationId,
    pub phenomenon: PhenomenonId,
    pub scale: PocScale,
    pub name: String,
    pub procedure: BoxProcedure,
}

/// Canonical cube content: one root realization and one surface refinement
/// rule. Resident render patches are derived from view demand at runtime.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeContent {
    pub classifier: BoxClassifier,
    pub root: CubeRealizationDefinition,
    pub finest_scale: PocScale,
    pub partition: CubeSurfacePartitionKernel,
}

impl CubeContent {
    pub fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![crate::usf_content::phenomena::cube::definition()],
            fields: vec![crate::usf_content::fields::boxes::BoxField::definition()],
            kernels: vec![CubeSurfacePartitionKernel::definition()],
            classifiers: vec![self.classifier.definition()],
            semantic_states: vec![
                crate::usf_content::semantic_states::solid_geometry::definition(),
            ],
        }
    }

    pub fn scenario() -> (Vec<PocScaleDomain>, Self) {
        let root_scale = PocScale::new(35);
        let finest_scale = PocScale::new(-35);
        let scale_domains = (finest_scale.label()..=root_scale.label())
            .rev()
            .map(|label| PocScaleDomain {
                scale: PocScale::new(label),
                parent: (label < root_scale.label()).then(|| PocScale::new(label + 1)),
                spacetime: ScaleSpacetime {
                    spatial_unit: 10.0_f64.powi(label),
                    spatial_unit_name: "m",
                    time_unit_name: "s",
                    ..ScaleSpacetime::IDENTITY
                },
            })
            .collect();
        let root = CubeRealizationDefinition {
            id: RealizationId::new(1),
            phenomenon: PhenomenonId::new(1),
            scale: root_scale,
            name: "Cosmic cube".into(),
            procedure: BoxProcedure {
                id: "cosmic-cube".into(),
                chart_id: SpatialChartId::new(1),
                center: [0.0; 3],
                half_extent: [1.0; 3],
            },
        };
        (
            scale_domains,
            Self {
                classifier: BoxClassifier,
                root,
                finest_scale,
                partition: CubeSurfacePartitionKernel,
            },
        )
    }

    /// Keep adjacent chart ratios derived from the owner-approved `10^s m`
    /// scale meaning; this rule belongs to the cube proof, not generic scales.
    pub fn validate(&self, scales: &[PocScaleDomain]) -> Result<(), &'static str> {
        if self.root.scale.label() != 35 || self.finest_scale.label() != -35 {
            return Err("cube proof must cover S+35 through S-35");
        }
        if scales.len() != 71
            || scales.iter().enumerate().any(|(index, scale)| {
                scale.scale.label() != 35 - index as i32
                    || scale.parent.map(PocScale::label)
                        != (scale.scale.label() > -35).then_some(scale.scale.label() + 1)
            })
        {
            return Err("cube proof needs all 71 adjacent scale domains");
        }
        if scales.iter().any(|domain| {
            let expected_metres_per_unit = 10.0_f64.powi(domain.scale.label());
            let actual = domain.spacetime.spatial_unit;
            domain.spacetime.spatial_unit_name != "m"
                || !actual.is_finite()
                || ((actual - expected_metres_per_unit) / expected_metres_per_unit).abs()
                    > 8.0 * f64::EPSILON
        }) {
            return Err("cube scale labels must map to 10^scale metres per local unit");
        }
        if self.root.id.get() == 0
            || self.root.phenomenon.get() == 0
            || !self.root.procedure.is_valid()
        {
            return Err("invalid canonical cube root");
        }
        Ok(())
    }
}

/// Compose this authored geometry and its scale chain into the POC Universe.
pub fn definition() -> Result<PocUniverseDefinition, PocUniverseError> {
    let (scale_domains, geometry) = CubeContent::scenario();
    let default_scale = geometry.root.scale;
    PocUniverseDefinition::from_content(PocContent {
        canonical_step: 1.0,
        canonical_time_unit: "s",
        scale_domains,
        default_scale,
        gravity_scales: Vec::new(),
        geometry: Some(geometry),
        gravity_scale_relations: Vec::new(),
    })
}
