use std::collections::BTreeSet;

use usf_core::phenomenon::PhenomenonId;

/// PointMassBody Phenomena selected to contribute to the POC's mass Field.
///
/// This is a content-authored Field-to-Phenomenon relation. An empty set means
/// that no Phenomena contribute; it does not mean "all".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MassFieldSources {
    ids: BTreeSet<PhenomenonId>,
}

impl MassFieldSources {
    pub fn new(phenomena: impl IntoIterator<Item = PhenomenonId>) -> Self {
        Self {
            ids: phenomena.into_iter().collect(),
        }
    }

    pub fn ids(&self) -> &BTreeSet<PhenomenonId> {
        &self.ids
    }

    pub fn contains(&self, phenomenon: PhenomenonId) -> bool {
        self.ids.contains(&phenomenon)
    }

    pub fn set(&mut self, phenomenon: PhenomenonId, contributes: bool) -> bool {
        if contributes {
            self.ids.insert(phenomenon)
        } else {
            self.ids.remove(&phenomenon)
        }
    }
}
