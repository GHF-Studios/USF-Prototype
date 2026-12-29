use usf_core::{
    definition::{DefinitionProperty, PhenomenonTypeDefinition},
    PhenomenonId,
};
use usf_ecs::{
    semantic::{Phenomenon, PhenomenonKind},
    Component,
};

pub const TYPE_ID: &str = "geometry.cube";

/// A spatial realization of accepted solid-geometry Semantic State.
pub struct Cube;

impl PhenomenonKind for Cube {}

#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct GeometryName(pub String);

#[derive(Component, Clone, Debug, PartialEq)]
pub struct GeometryMesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

pub fn manifestation(
    id: PhenomenonId,
    name: String,
    geometry: &crate::usf_content::semantic_states::solid_geometry::SolidGeometry,
) -> (Phenomenon<Cube>, GeometryName, GeometryMesh) {
    let procedure = crate::usf_content::fields::boxes::BoxProcedure {
        id: geometry.procedure_id.clone(),
        phenomenon_id: id,
        center: geometry.center,
        half_extent: geometry.half_extent,
    };
    let (vertices, triangles) = procedure.mesh();
    (
        Phenomenon::new(id),
        GeometryName(name),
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
