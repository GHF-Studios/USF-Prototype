use usf_core::{
    definition::{DefinitionProperty, SemanticStateDefinition},
    semantic_state::{SemanticState, SemanticStateId},
};

pub const DEFINITION_ID: &str = "geometry.solid";

/// Accepted interpretation of one classified box procedure.
#[derive(Clone, Debug, PartialEq)]
pub struct SolidGeometry {
    pub center: [f64; 3],
    pub half_extent: [f64; 3],
}

/// A classified geometry state is about one Field procedure. A Phenomenon
/// may later be materialized from it, but is not the state’s subject.
pub type SolidGeometryState = SemanticState<SolidGeometry, String>;

pub fn instance(procedure_id: String, state: SolidGeometry) -> SolidGeometryState {
    SemanticState::new(
        SemanticStateId::new(format!("solid-geometry:{procedure_id}")),
        procedure_id,
        state,
    )
}

pub fn definition() -> SemanticStateDefinition {
    SemanticStateDefinition {
        id: DEFINITION_ID.into(),
        name: "Solid geometry".into(),
        rust_type: std::any::type_name::<SolidGeometry>().into(),
        description: "Accepted geometric classification derived from one analytical box procedure."
            .into(),
        properties: vec![
            property("center", "[f64; 3]", "Center in this scale-local chart."),
            property(
                "half_extent",
                "[f64; 3]",
                "Positive half-size along each local axis.",
            ),
        ],
    }
}

fn property(name: &str, rust_type: &str, description: &str) -> DefinitionProperty {
    DefinitionProperty {
        name: name.into(),
        rust_type: rust_type.into(),
        description: description.into(),
    }
}
