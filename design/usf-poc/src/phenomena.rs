#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhenomenonId(pub u64);

impl PhenomenonId {
    pub const UNIVERSE: Self = Self(0);
    pub const MASS_A: Self = Self(1);
    pub const MASS_B: Self = Self(2);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phenomenon {
    pub id: PhenomenonId,
    pub name: String,
    pub kind: String,
    pub parent: Option<PhenomenonId>,
}

pub fn initial_hierarchy() -> Vec<Phenomenon> {
    vec![
        Phenomenon {
            id: PhenomenonId::UNIVERSE,
            name: "Universe".into(),
            kind: "POC grouping root".into(),
            parent: None,
        },
        Phenomenon {
            id: PhenomenonId::MASS_A,
            name: "Mass A".into(),
            kind: "Point mass".into(),
            parent: Some(PhenomenonId::UNIVERSE),
        },
        Phenomenon {
            id: PhenomenonId::MASS_B,
            name: "Mass B".into(),
            kind: "Point mass".into(),
            parent: Some(PhenomenonId::UNIVERSE),
        },
    ]
}

pub fn is_permanent(id: PhenomenonId) -> bool {
    matches!(id, PhenomenonId::MASS_A | PhenomenonId::MASS_B)
}

#[cfg(test)]
mod tests {
    use super::{PhenomenonId, initial_hierarchy, is_permanent};

    #[test]
    fn two_permanent_masses_are_children_of_the_universe() {
        let hierarchy = initial_hierarchy();
        let universe = hierarchy
            .iter()
            .find(|phenomenon| phenomenon.id == PhenomenonId::UNIVERSE)
            .unwrap();
        let masses: Vec<_> = hierarchy
            .iter()
            .filter(|phenomenon| phenomenon.parent == Some(universe.id))
            .map(|phenomenon| phenomenon.id)
            .collect();

        assert_eq!(masses, [PhenomenonId::MASS_A, PhenomenonId::MASS_B]);
        assert!(is_permanent(PhenomenonId::MASS_A));
        assert!(is_permanent(PhenomenonId::MASS_B));
        assert!(!is_permanent(PhenomenonId(3)));
    }
}
