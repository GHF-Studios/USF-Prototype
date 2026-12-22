pub use usf::phenomenon::PhenomenonId;

pub const UNIVERSE_ID: PhenomenonId = PhenomenonId::new(0);
pub const MASS_A_ID: PhenomenonId = PhenomenonId::new(1);
pub const MASS_B_ID: PhenomenonId = PhenomenonId::new(2);
pub const POINT_MASS_TYPE_ID: &str = "point-mass";
pub(crate) const POINT_MASS_MASS_PROPERTY_ID: &str = "mass";
pub(crate) const POINT_MASS_POSITION_PROPERTY_ID: &str = "position";
pub(crate) const POINT_MASS_VELOCITY_PROPERTY_ID: &str = "velocity";

pub fn is_permanent(id: PhenomenonId) -> bool {
    matches!(id, MASS_A_ID | MASS_B_ID)
}

#[cfg(test)]
mod tests {
    use super::{is_permanent, PhenomenonId, MASS_A_ID, MASS_B_ID};

    #[test]
    fn only_the_two_default_mass_identities_are_permanent() {
        assert!(is_permanent(MASS_A_ID));
        assert!(is_permanent(MASS_B_ID));
        assert!(!is_permanent(PhenomenonId::new(3)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMass {
    pub phenomenon: PhenomenonId,
    pub mass: f64,
    pub position: crate::gravity::Vec3,
    pub velocity: crate::gravity::Vec3,
}

impl usf::phenomenon::Phenomenon for PointMass {
    fn id(&self) -> PhenomenonId {
        self.phenomenon
    }
}
