use crate::usf_content::scales::PocScale;
use usf_core::{
    PhenomenonId, RealizationId, SpatialChartId,
    definition::{DefinitionProperty, PhenomenonTypeDefinition},
};
use usf_ecs::{Component, semantic::PhenomenonKind};

pub const TYPE_ID: &str = "geometry.cube";

/// A spatial realization of accepted solid-geometry Semantic State.
pub struct Cube;

impl PhenomenonKind for Cube {}

#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct CubeName(pub String);

#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct CubeRealizationName(pub String);

#[derive(Component, Clone, Debug, PartialEq)]
pub struct GeometryMesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// A computational instance of a logical Cube in one scale-local chart.
/// Geometry and accepted semantic state belong to this realization, not to
/// the logical Phenomenon entity.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct CubeRealization {
    pub id: RealizationId,
    pub phenomenon: PhenomenonId,
    pub chart_id: SpatialChartId,
    pub scale: PocScale,
    pub procedure_id: String,
}

/// Associates accepted scale-local semantic state with its realization.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealizationSubject(pub RealizationId);

pub fn manifestation(
    id: PhenomenonId,
    chart_id: SpatialChartId,
    name: String,
    geometry: &crate::usf_content::semantic_states::solid_geometry::SolidGeometry,
) -> (CubeRealizationName, GeometryMesh) {
    let procedure = crate::usf_content::fields::boxes::BoxProcedure {
        id: geometry.procedure_id.clone(),
        phenomenon_id: id,
        chart_id,
        center: geometry.center,
        half_extent: geometry.half_extent,
    };
    let (vertices, triangles) = procedure.mesh();
    (
        CubeRealizationName(name),
        GeometryMesh {
            vertices,
            triangles,
        },
    )
}

pub fn definition() -> PhenomenonTypeDefinition {
    PhenomenonTypeDefinition {
        id: TYPE_ID.into(),
        name: "Cube region".into(),
        rust_type: std::any::type_name::<Cube>().into(),
        description: "A scale-local spatial manifestation of accepted box geometry. Multiple ECS entities may realize one logical Phenomenon across scales.".into(),
        properties: vec![
            DefinitionProperty { name: "center".into(), rust_type: "[f64; 3]".into(), description: "Center in the local chart.".into() },
            DefinitionProperty { name: "half_extent".into(), rust_type: "[f64; 3]".into(), description: "Half-size along local axes.".into() },
        ],
    }
}
