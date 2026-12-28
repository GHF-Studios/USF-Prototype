use crate::math::Vec3;
use crate::usf_content::semantic_states::spherical_mass::SphericalMass;
use usf_core::definition::{DefinitionProperty, PhenomenonTypeDefinition};
use usf_ecs::{
    semantic::{Phenomenon, PhenomenonKind},
    Component,
};

pub use usf_core::phenomenon::PhenomenonId;

pub const MASS_A_ID: PhenomenonId = PhenomenonId::new(1);
pub const MASS_B_ID: PhenomenonId = PhenomenonId::new(2);
pub const POINT_MASS_TYPE_ID: &str = "spherical-mass";
pub const POINT_MASS_RADIUS_PROPERTY_ID: &str = "radius";
pub const POINT_MASS_DENSITY_PROPERTY_ID: &str = "average_density";
pub const POINT_MASS_POSITION_PROPERTY_ID: &str = "position";
pub const POINT_MASS_VELOCITY_PROPERTY_ID: &str = "velocity";

/// A point-mass Phenomenon kind materialized from spherical-mass semantics.
pub struct PointMass;

impl PhenomenonKind for PointMass {}

/// Authored display identity for one Phenomenon. It is not inferred from its
/// Mass Field procedure or from its Phenomenon ID.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct PhenomenonName(pub String);

impl PointMass {
    /// Build this Phenomenon's ECS manifestation from its accepted semantic
    /// value. The caller owns when that bundle enters the accepted World.
    pub fn manifestation(
        id: PhenomenonId,
        name: String,
        state: SphericalMass,
    ) -> (
        Phenomenon<Self>,
        PhenomenonName,
        Position,
        Velocity,
        SphericalExtent,
        AverageDensity,
    ) {
        (
            Phenomenon::<Self>::new(id),
            PhenomenonName(name),
            Position(state.position),
            Velocity(state.velocity),
            SphericalExtent(state.radius),
            AverageDensity(state.average_density),
        )
    }

    /// Rust-authored description of this Phenomenon kind, kept with its
    /// marker and property components so the inventory does not duplicate it.
    pub fn definition() -> PhenomenonTypeDefinition {
        PhenomenonTypeDefinition {
            id: POINT_MASS_TYPE_ID.into(),
            name: "Uniform-density sphere".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "A PointMass Phenomenon realization is identified by its Phenomenon component and composed from separate position, velocity, spherical extent, and average-density components. Total mass is classified from extent and density.".into(),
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
        }
    }
}

/// Position of a point-mass Phenomenon in the POC's spatial model.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Position(pub Vec3);

/// Velocity of a point-mass Phenomenon in the POC's spatial model.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Velocity(pub Vec3);

/// Spherical physical extent of a point-mass Phenomenon.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SphericalExtent(pub f64);

/// Average density used by the POC's uniform-sphere mass model.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct AverageDensity(pub f64);

/// Convenience projection used by pair mechanics and workbench observation.
/// The accepted source remains `SphericalMassSemanticState` in the USF ECS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMassBody {
    id: PhenomenonId,
    state: SphericalMass,
}

impl PointMassBody {
    pub const fn new(id: PhenomenonId, state: SphericalMass) -> Self {
        Self { id, state }
    }

    pub const fn id(&self) -> PhenomenonId {
        self.id
    }

    pub const fn state(&self) -> &SphericalMass {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut SphericalMass {
        &mut self.state
    }
}
