use crate::gravity::Vec3;
use usf_core::phenomenon::Phenomenon;

pub use usf_core::phenomenon::PhenomenonId;

pub const UNIVERSE_ID: PhenomenonId = PhenomenonId::new(0);
pub const MASS_A_ID: PhenomenonId = PhenomenonId::new(1);
pub const MASS_B_ID: PhenomenonId = PhenomenonId::new(2);
pub const POINT_MASS_TYPE_ID: &str = "point-mass";
pub const POINT_MASS_MASS_PROPERTY_ID: &str = "mass";
pub const POINT_MASS_POSITION_PROPERTY_ID: &str = "position";
pub const POINT_MASS_VELOCITY_PROPERTY_ID: &str = "velocity";
pub const ANCHORED_MASS_TYPE_ID: &str = "anchored-mass";
pub const ANCHORED_MASS_MASS_PROPERTY_ID: &str = "mass";
pub const ANCHORED_MASS_POSITION_PROPERTY_ID: &str = "position";

/// Content-owned PointMass state; identity is carried by Core `Phenomenon<T>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMassState {
    pub mass: f64,
    pub position: Vec3,
    pub velocity: Vec3,
}

pub type PointMassPhenomenon = Phenomenon<PointMassState>;

/// A POC Phenomenon whose mass and position contribute to Fields while its
/// definition keeps it fixed in the world. It has no velocity or evolution
/// state, unlike `PointMassState`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchoredMassState {
    pub mass: f64,
    pub position: Vec3,
}

pub type AnchoredMassPhenomenon = Phenomenon<AnchoredMassState>;

pub fn is_permanent(id: PhenomenonId) -> bool {
    matches!(id, MASS_A_ID | MASS_B_ID)
}
