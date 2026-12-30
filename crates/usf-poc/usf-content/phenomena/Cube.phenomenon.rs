use crate::usf_content::{
    capabilities::mesh::Mesh, math::geometry::cube::CubeGeometry, scales::PocScale,
};
use usf_core::{
    PhenomenonId, RealizationId, SpatialChartId,
    definition::{DefinitionProperty, PhenomenonTypeDefinition},
};
use usf_ecs::{
    Component,
    semantic::{Phenomenon, PhenomenonKind},
};

pub const TYPE_ID: &str = "geometry.cube";

/// A scale-local cube-region Phenomenon kind.
pub struct Cube;

impl PhenomenonKind for Cube {}

#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct CubeName(pub String);

/// Scale-local data attached to the ECS Entity of one Cube Phenomenon.
///
/// A finer-scale subregion receives a new `PhenomenonId`; it is not another
/// realization of the same cross-scale identity.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct CubeRealization {
    pub id: RealizationId,
    pub chart_id: SpatialChartId,
    pub scale: PocScale,
    pub procedure_id: String,
}

/// Associates accepted scale-local semantic state with its realization.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealizationSubject(pub RealizationId);

pub fn manifestation(
    id: PhenomenonId,
    name: String,
    geometry: &crate::usf_content::semantic_states::solid_geometry::SolidGeometry,
) -> (Phenomenon<Cube>, CubeName, Mesh) {
    let geometry = CubeGeometry {
        bounds: geometry.bounds,
    };
    let mesh = geometry
        .mesh()
        .expect("accepted solid geometry has finite positive extents");
    (Phenomenon::new(id), CubeName(name), Mesh(mesh))
}

pub fn definition() -> PhenomenonTypeDefinition {
    PhenomenonTypeDefinition {
        id: TYPE_ID.into(),
        name: "Cube region".into(),
        rust_type: std::any::type_name::<Cube>().into(),
        description: "One scale-local cube-region Phenomenon. A finer-scale subregion is a separately identified Phenomenon related to its coarser containing region.".into(),
        properties: vec![
            DefinitionProperty { name: "center".into(), rust_type: std::any::type_name::<crate::Point3>().into(), description: "Derived center in the local chart.".into() },
            DefinitionProperty { name: "half_extent".into(), rust_type: std::any::type_name::<crate::Vec3>().into(), description: "Derived half-size along local axes.".into() },
        ],
    }
}
