use crate::usf_content::classifiers::boxes::BoxClassifier;
use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::math::geometry::cube::CubeSurfaceRefinement;
use crate::usf_content::scales::{PocScale, PocScaleDomain};
use usf_core::{PhenomenonId, RealizationId, definition::DefinitionInventory};

/// Canonical chart IDs use the lower half of the `SpatialChartId` range.
/// Runtime-only surface patches reserve the upper half so view residency
/// cannot consume IDs later used by authored realizations.
pub const CANONICAL_CHART_ID_LIMIT: u64 = 1 << 63;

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
    pub surface_refinement: CubeSurfaceRefinement,
}

impl CubeContent {
    pub fn inventory(&self) -> DefinitionInventory {
        DefinitionInventory {
            phenomenon_types: vec![crate::usf_content::phenomena::cube::definition()],
            fields: vec![crate::usf_content::fields::boxes::BoxField::definition()],
            kernels: Vec::new(),
            classifiers: vec![self.classifier.definition()],
            semantic_states: vec![
                crate::usf_content::semantic_states::solid_geometry::definition(),
            ],
        }
    }

    /// Keep adjacent chart ratios derived from the owner-approved `10^s m`
    /// scale meaning; this rule belongs to cube content, not generic scales.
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
            || self.root.procedure.chart_id.get() >= CANONICAL_CHART_ID_LIMIT
            || !self.root.procedure.is_valid()
        {
            return Err("invalid canonical cube root or chart ID");
        }
        Ok(())
    }
}
