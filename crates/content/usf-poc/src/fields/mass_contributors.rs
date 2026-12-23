use std::collections::BTreeSet;

use usf_core::phenomenon::PhenomenonId;

/// Mass-bearing Phenomena selected to contribute to the POC's mass Field.
///
/// An empty set means that no Phenomena contribute. It does not mean "all".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MassFieldContributors {
    ids: BTreeSet<PhenomenonId>,
}

impl MassFieldContributors {
    /// Select exactly these Phenomenon identities; duplicates collapse.
    pub fn new(contributors: impl IntoIterator<Item = PhenomenonId>) -> Self {
        Self {
            ids: contributors.into_iter().collect(),
        }
    }

    /// Return the selected stable Phenomenon identities in sorted order.
    pub fn ids(&self) -> &BTreeSet<PhenomenonId> {
        &self.ids
    }

    /// Return whether this Phenomenon contributes to the mass Field.
    pub fn contains(&self, phenomenon: PhenomenonId) -> bool {
        self.ids.contains(&phenomenon)
    }

    /// Add or remove one selected identity. Returns whether the set changed.
    pub fn set(&mut self, phenomenon: PhenomenonId, contributes: bool) -> bool {
        if contributes {
            self.ids.insert(phenomenon)
        } else {
            self.ids.remove(&phenomenon)
        }
    }
}
