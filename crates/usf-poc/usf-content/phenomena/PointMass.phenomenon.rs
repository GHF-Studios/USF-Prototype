use crate::math::Vec3;
use usf_core::definition::{DefinitionProperty, PhenomenonTypeDefinition};
use usf_ecs::{semantic::PhenomenonKind, Component};

pub use usf_core::phenomenon::PhenomenonId;

pub const MASS_A_ID: PhenomenonId = PhenomenonId::new(1);
pub const MASS_B_ID: PhenomenonId = PhenomenonId::new(2);
pub const POINT_MASS_TYPE_ID: &str = "spherical-mass";
pub const POINT_MASS_RADIUS_PROPERTY_ID: &str = "radius";
pub const POINT_MASS_DENSITY_PROPERTY_ID: &str = "average_density";
pub const POINT_MASS_POSITION_PROPERTY_ID: &str = "position";
pub const POINT_MASS_VELOCITY_PROPERTY_ID: &str = "velocity";

/// A point-mass Phenomenon kind. Its properties are separate ECS components.
pub struct PointMass;

impl PhenomenonKind for PointMass {}

impl PointMass {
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
            manifested_by_fields: vec![crate::usf_content::fields::mass::MassField::DEFINITION_ID.into()],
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

/// Content-owned point-mass state used by pure POC algorithms and observations.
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
}

/// POC data record used to initialize or observe a point-mass Phenomenon.
/// The live ECS Phenomenon is `Phenomenon<PointMass>` with property components.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMassBody {
    id: PhenomenonId,
    state: PointMassState,
}

impl PointMassBody {
    pub const fn new(id: PhenomenonId, state: PointMassState) -> Self {
        Self { id, state }
    }

    pub const fn id(&self) -> PhenomenonId {
        self.id
    }

    pub const fn state(&self) -> &PointMassState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut PointMassState {
        &mut self.state
    }
}

pub fn is_permanent(id: PhenomenonId) -> bool {
    matches!(id, MASS_A_ID | MASS_B_ID)
}
