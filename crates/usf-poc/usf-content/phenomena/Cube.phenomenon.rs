use crate::{
    math::Vec3,
    usf_content::{geometry::cube::CubeGeometry, scales::PocScale},
};
use usf_core::{
    definition::{DefinitionProperty, PhenomenonTypeDefinition},
    PhenomenonId, RealizationId, SpatialChartId,
};
use usf_ecs::{semantic::PhenomenonKind, Component};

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
    name: String,
    geometry: &crate::usf_content::semantic_states::solid_geometry::SolidGeometry,
) -> (CubeRealizationName, GeometryMesh) {
    let geometry = CubeGeometry {
        center: crate::Point3(geometry.center),
        half_extent: Vec3(geometry.half_extent),
    };
    let mesh = geometry
        .mesh()
        .expect("accepted solid geometry has finite positive extents");
    (
        CubeRealizationName(name),
        GeometryMesh {
            vertices: mesh.vertices.into_iter().map(|vertex| vertex.0).collect(),
            triangles: mesh.triangles,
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
