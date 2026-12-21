pub use usf::phenomenon::PhenomenonId;

pub const UNIVERSE_ID: PhenomenonId = PhenomenonId::new(0);
pub const MASS_A_ID: PhenomenonId = PhenomenonId::new(1);
pub const MASS_B_ID: PhenomenonId = PhenomenonId::new(2);
pub const POINT_MASS_TYPE_ID: &str = "point-mass";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phenomenon {
    pub id: PhenomenonId,
    /// Declared POC type; presentation grouping records have no type.
    pub type_id: Option<&'static str>,
    pub name: String,
    pub kind: String,
    pub parent: Option<PhenomenonId>,
}

impl usf::phenomenon::Phenomenon for Phenomenon {
    fn id(&self) -> PhenomenonId {
        self.id
    }
}

pub fn initial_hierarchy() -> Vec<Phenomenon> {
    vec![
        Phenomenon {
            id: UNIVERSE_ID,
            type_id: None,
            name: "Universe".into(),
            kind: "POC grouping root".into(),
            parent: None,
        },
        Phenomenon {
            id: MASS_A_ID,
            type_id: Some(POINT_MASS_TYPE_ID),
            name: "Mass A".into(),
            kind: "Point mass".into(),
            parent: Some(UNIVERSE_ID),
        },
        Phenomenon {
            id: MASS_B_ID,
            type_id: Some(POINT_MASS_TYPE_ID),
            name: "Mass B".into(),
            kind: "Point mass".into(),
            parent: Some(UNIVERSE_ID),
        },
    ]
}

pub fn is_permanent(id: PhenomenonId) -> bool {
    matches!(id, MASS_A_ID | MASS_B_ID)
}

#[cfg(test)]
mod tests {
    use super::{MASS_A_ID, MASS_B_ID, PhenomenonId, UNIVERSE_ID, initial_hierarchy, is_permanent};

    #[test]
    fn two_permanent_masses_are_children_of_the_universe() {
        let hierarchy = initial_hierarchy();
        let universe = hierarchy
            .iter()
            .find(|phenomenon| phenomenon.id == UNIVERSE_ID)
            .unwrap();
        let masses: Vec<_> = hierarchy
            .iter()
            .filter(|phenomenon| phenomenon.parent == Some(universe.id))
            .map(|phenomenon| phenomenon.id)
            .collect();

        assert_eq!(masses, [MASS_A_ID, MASS_B_ID]);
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
