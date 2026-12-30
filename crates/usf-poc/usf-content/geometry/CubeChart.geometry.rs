use crate::usf_content::scales::PocScale;
use usf_core::SpatialChartId;

/// A spatial coordinate chart exists independently of which geometric
/// presentation patches are currently resident in it.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeChartDefinition {
    pub id: SpatialChartId,
    pub scale: PocScale,
    pub name: String,
    pub local_center: [f64; 3],
    pub local_half_extent: [f64; 3],
}
