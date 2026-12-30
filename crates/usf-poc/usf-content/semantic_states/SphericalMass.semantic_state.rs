use crate::{Point3, Vec3};
use usf_core::{
    definition::{DefinitionProperty, SemanticStateDefinition},
    phenomenon::PhenomenonId,
    semantic_state::{SemanticState, SemanticStateId},
};

pub const DEFINITION_ID: &str = "spherical-mass";

/// Accepted semantic interpretation of one procedural mass Field shape.
/// The value is independent of its PointMass ECS manifestation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphericalMass {
    pub position: Point3,
    pub velocity: Vec3,
    pub radius: f64,
    pub average_density: f64,
    pub total_mass: f64,
}

impl SphericalMass {
    pub fn mass(&self) -> Option<f64> {
        self.is_valid().then_some(self.total_mass)
    }

    pub fn is_valid(self) -> bool {
        self.position.is_finite()
            && self.velocity.is_finite()
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.average_density.is_finite()
            && self.average_density >= 0.0
            && self.total_mass.is_finite()
            && self.total_mass >= 0.0
    }
}

pub type SphericalMassSemanticState = SemanticState<SphericalMass, PhenomenonId>;

pub fn instance(id: PhenomenonId, state: SphericalMass) -> SphericalMassSemanticState {
    SemanticState::new(
        SemanticStateId::new(format!("spherical-mass:{}", id.get())),
        id,
        state,
    )
}

pub fn definition() -> SemanticStateDefinition {
    SemanticStateDefinition {
        id: DEFINITION_ID.into(),
        name: "Spherical mass".into(),
        rust_type: std::any::type_name::<SphericalMass>().into(),
        description: "Complete accepted semantic interpretation of a uniform spherical mass procedure, including its scale-local point, local velocity, extent, density, and derived total mass.".into(),
        properties: vec![
            property("position", std::any::type_name::<Point3>(), "Center in the local spatial chart."),
            property("velocity", std::any::type_name::<Vec3>(), "Velocity in the local chart and local time."),
            property("radius", "f64", "Uniform spherical extent."),
            property("average_density", "f64", "Uniform density."),
            property("mass", "f64", "Derived total mass."),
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
