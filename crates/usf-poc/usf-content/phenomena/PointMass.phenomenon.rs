use crate::math::Vec3;
use usf_bevy_host::definition::{DefinitionProperty, PhenomenonTypeDefinition};
use usf_core::phenomenon::Phenomenon;

pub use usf_core::phenomenon::PhenomenonId;

pub const MASS_A_ID: PhenomenonId = PhenomenonId::new(1);
pub const MASS_B_ID: PhenomenonId = PhenomenonId::new(2);
pub const POINT_MASS_TYPE_ID: &str = "spherical-mass";
pub const POINT_MASS_RADIUS_PROPERTY_ID: &str = "radius";
pub const POINT_MASS_DENSITY_PROPERTY_ID: &str = "average_density";
pub const POINT_MASS_POSITION_PROPERTY_ID: &str = "position";
pub const POINT_MASS_VELOCITY_PROPERTY_ID: &str = "velocity";

/// Content-owned PointMass state; identity is carried by Core `Phenomenon<T>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMassState {
    /// Radius of the uniform spherical mass distribution, in world units.
    pub radius: f64,
    /// Uniform density, representing the sphere's average density.
    pub average_density: f64,
    pub position: Vec3,
    pub velocity: Vec3,
}

impl PointMassState {
    /// Total mass implied by the spherical extent and average density.
    /// Invalid or overflowing physical properties have no mass classification.
    pub fn mass(&self) -> Option<f64> {
        crate::usf_content::classifiers::mass::classify(self)
            .map(|classification| classification.total_mass)
    }

    /// Rust-authored description of this Phenomenon type, kept beside its
    /// state and behavior so the content catalog does not duplicate it.
    pub fn definition() -> PhenomenonTypeDefinition {
        PhenomenonTypeDefinition {
            id: POINT_MASS_TYPE_ID.into(),
            name: "Uniform-density sphere".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "A spherical mass Phenomenon owns its identity, radius, average density, position, and velocity. Total mass is derived from sphere volume and density.".into(),
            properties: vec![
                DefinitionProperty {
                    name: "mass".into(),
                    rust_type: std::any::type_name::<f64>().into(),
                    description: "Derived total mass; read-only.".into(),
                },
                DefinitionProperty {
                    name: POINT_MASS_RADIUS_PROPERTY_ID.into(),
                    rust_type: std::any::type_name::<f64>().into(),
                    description: "Finite positive spherical radius in world units.".into(),
                },
                DefinitionProperty {
                    name: POINT_MASS_DENSITY_PROPERTY_ID.into(),
                    rust_type: std::any::type_name::<f64>().into(),
                    description: "Finite nonnegative uniform average density.".into(),
                },
                DefinitionProperty {
                    name: POINT_MASS_POSITION_PROPERTY_ID.into(),
                    rust_type: std::any::type_name::<Vec3>().into(),
                    description: "Position in world coordinates.".into(),
                },
                DefinitionProperty {
                    name: POINT_MASS_VELOCITY_PROPERTY_ID.into(),
                    rust_type: std::any::type_name::<Vec3>().into(),
                    description: "Velocity in world coordinates.".into(),
                },
            ],
            manifested_by_fields: vec![crate::usf_content::fields::mass::MassField::DEFINITION_ID.into()],
        }
    }
}

pub type PointMass = Phenomenon<PointMassState>;

pub fn is_permanent(id: PhenomenonId) -> bool {
    matches!(id, MASS_A_ID | MASS_B_ID)
}
