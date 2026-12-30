use crate::math::geometry::Aabb3;
use crate::usf_content::classifiers::boxes::BoxClassifier;
use crate::usf_content::fields::boxes::BoxProcedure;
use crate::usf_content::math::geometry::cube::CubeSurfaceRefinement;
use crate::usf_content::geometry_content::{CubeContent, CubeRealizationDefinition};
use crate::usf_content::scales::{PocScale, PocScaleDomain, ScaleSpacetime};
use crate::usf_content::universes::poc::{PocContent, PocUniverseDefinition, PocUniverseError};
use crate::{Point3, Vec3};
use usf_core::{PhenomenonId, RealizationId, SpatialChartId};

fn content() -> (Vec<PocScaleDomain>, CubeContent) {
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
            bounds: Aabb3::from_center_half_extent(Point3::ORIGIN, Vec3([1.0; 3]))
                .expect("authored cube bounds are valid"),
        },
    };
    (
        scale_domains,
        CubeContent {
            classifier: BoxClassifier,
            root,
            finest_scale,
            surface_refinement: CubeSurfaceRefinement::new(10, 0.005)
                .expect("authored cube refinement values are valid"),
        },
    )
}

/// Compose this authored geometry and its scale chain into the POC Universe.
pub fn definition() -> Result<PocUniverseDefinition, PocUniverseError> {
    let (scale_domains, geometry) = content();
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
