use std::collections::{BTreeMap, BTreeSet};

use usf_core::{field::FieldId, phenomenon::PhenomenonId};

/// Content-authored Field-to-Phenomenon memberships for this POC.
///
/// The relation stores logical USF identities. The runtime may use ECS
/// entities to store the participants, but those handles are not the link.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldPhenomenonRelations {
    contributors: BTreeMap<FieldId, BTreeSet<PhenomenonId>>,
}

impl FieldPhenomenonRelations {
    /// Build the initial authored relation set for one Field.
    pub fn from_contributors(
        field: FieldId,
        contributors: impl IntoIterator<Item = PhenomenonId>,
    ) -> Self {
        let members = contributors.into_iter().collect::<BTreeSet<_>>();
        let mut relations = Self::default();
        if !members.is_empty() {
            relations.contributors.insert(field, members);
        }
        relations
    }

    pub fn contributors(&self, field: &FieldId) -> Option<&BTreeSet<PhenomenonId>> {
        self.contributors.get(field)
    }

    pub fn set(&mut self, field: FieldId, phenomenon: PhenomenonId, contributes: bool) -> bool {
        if contributes {
            self.contributors
                .entry(field)
                .or_default()
                .insert(phenomenon)
        } else {
            let Some(members) = self.contributors.get_mut(&field) else {
                return false;
            };
            let changed = members.remove(&phenomenon);
            if members.is_empty() {
                self.contributors.remove(&field);
            }
            changed
        }
    }

    pub fn remove_phenomenon(&mut self, phenomenon: PhenomenonId) {
        for members in self.contributors.values_mut() {
            members.remove(&phenomenon);
        }
        self.contributors.retain(|_, members| !members.is_empty());
    }
}
