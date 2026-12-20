#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhenomenonId(pub u64);

impl PhenomenonId {
    pub const UNIVERSE: Self = Self(0);
    pub const MASS_A: Self = Self(1);
    pub const MASS_B: Self = Self(2);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phenomenon {
    pub id: PhenomenonId,
    pub name: &'static str,
    pub kind: &'static str,
    pub parent: Option<PhenomenonId>,
}

pub const HIERARCHY: [Phenomenon; 3] = [
    Phenomenon {
        id: PhenomenonId::UNIVERSE,
        name: "Universe",
        kind: "POC grouping root",
        parent: None,
    },
    Phenomenon {
        id: PhenomenonId::MASS_A,
        name: "Mass A",
        kind: "Point mass",
        parent: Some(PhenomenonId::UNIVERSE),
    },
    Phenomenon {
        id: PhenomenonId::MASS_B,
        name: "Mass B",
        kind: "Point mass",
        parent: Some(PhenomenonId::UNIVERSE),
    },
];

pub fn by_id(id: PhenomenonId) -> Option<&'static Phenomenon> {
    HIERARCHY.iter().find(|phenomenon| phenomenon.id == id)
}

#[cfg(test)]
mod tests {
    use super::{HIERARCHY, PhenomenonId, by_id};

    #[test]
    fn two_persistent_masses_are_children_of_the_universe() {
        let universe = by_id(PhenomenonId::UNIVERSE).unwrap();
        let masses: Vec<_> = HIERARCHY
            .iter()
            .filter(|phenomenon| phenomenon.parent == Some(universe.id))
            .map(|phenomenon| phenomenon.id)
            .collect();

        assert_eq!(masses, [PhenomenonId::MASS_A, PhenomenonId::MASS_B]);
    }
}
