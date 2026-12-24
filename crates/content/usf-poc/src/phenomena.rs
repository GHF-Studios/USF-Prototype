use crate::{gravity::Vec3, mass_classifier::MassClassifier};
use usf_core::phenomenon::Phenomenon;

pub use usf_core::phenomenon::PhenomenonId;

pub const UNIVERSE_ID: PhenomenonId = PhenomenonId::new(0);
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
    pub fn mass(&self) -> f64 {
        MassClassifier::classify_state(self)
            .map_or(f64::NAN, |classification| classification.total_mass)
    }
}

pub type PointMassPhenomenon = Phenomenon<PointMassState>;

pub fn is_permanent(id: PhenomenonId) -> bool {
    matches!(id, MASS_A_ID | MASS_B_ID)
}
