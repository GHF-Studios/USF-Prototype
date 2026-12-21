//! Workbench-owned selection. Core observation remains focused on one Phenomenon.
use std::collections::BTreeSet;
use usf::phenomenon::PhenomenonId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SelectionKey {
    Phenomenon(PhenomenonId),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionState {
    selected: BTreeSet<PhenomenonId>,
    anchor: Option<PhenomenonId>,
    focused: Option<PhenomenonId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionSummary {
    pub selected: Vec<SelectionKey>,
    pub focused: Option<PhenomenonId>,
    pub count: usize,
}

impl SelectionState {
    pub fn summary(&self) -> SelectionSummary {
        let selected = self
            .selected
            .iter()
            .copied()
            .map(SelectionKey::Phenomenon)
            .collect::<Vec<_>>();
        SelectionSummary {
            count: selected.len(),
            selected,
            focused: self.focused,
        }
    }

    pub fn contains(&self, id: PhenomenonId) -> bool {
        self.selected.contains(&id)
    }

    pub fn focused(&self) -> Option<PhenomenonId> {
        self.focused
    }

    pub fn select_only(&mut self, id: PhenomenonId) {
        self.selected.clear();
        self.selected.insert(id);
        self.anchor = Some(id);
        self.focused = Some(id);
    }

    pub fn toggle(&mut self, id: PhenomenonId) {
        self.anchor = Some(id);
        if !self.selected.insert(id) {
            self.selected.remove(&id);
        }
        self.focused = if self.selected.contains(&id) {
            Some(id)
        } else {
            self.selected.iter().next_back().copied()
        };
    }

    /// Extend from the last non-Shift click using the order currently displayed.
    pub fn extend_range(&mut self, id: PhenomenonId, displayed: &[PhenomenonId]) {
        let Some(target) = displayed.iter().position(|candidate| *candidate == id) else {
            return;
        };
        let anchor_id = self
            .anchor
            .filter(|anchor| displayed.contains(anchor))
            .unwrap_or(id);
        let anchor = displayed
            .iter()
            .position(|candidate| *candidate == anchor_id)
            .unwrap_or(target);
        self.selected = displayed[anchor.min(target)..=anchor.max(target)]
            .iter()
            .copied()
            .collect();
        self.anchor = Some(anchor_id);
        self.focused = Some(id);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Drop IDs absent from the latest snapshot and invalidate range anchors.
    pub fn reconcile(&mut self, current: &[PhenomenonId]) {
        self.selected.retain(|id| current.contains(id));
        if self.anchor.is_some_and(|id| !current.contains(&id)) {
            self.anchor = None;
        }
        if self.focused.is_some_and(|id| !self.selected.contains(&id)) {
            self.focused = self.selected.iter().next_back().copied();
        }
    }

    /// Synchronize a single-focus interaction such as a viewport pick.
    pub fn focus_only(&mut self, focused: Option<PhenomenonId>) {
        match focused {
            Some(id) => self.select_only(id),
            None => self.clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SelectionKey, SelectionState};
    use usf::phenomenon::PhenomenonId;

    fn id(value: u64) -> PhenomenonId {
        PhenomenonId::new(value)
    }

    #[test]
    fn click_selects_one_and_summary_is_typed() {
        let mut state = SelectionState::default();
        state.select_only(id(1));
        assert_eq!(state.summary().selected, [SelectionKey::Phenomenon(id(1))]);
        assert_eq!(state.focused(), Some(id(1)));
    }

    #[test]
    fn toggle_adds_and_removes_without_losing_valid_focus() {
        let mut state = SelectionState::default();
        state.select_only(id(1));
        state.toggle(id(2));
        assert_eq!(state.summary().count, 2);
        state.toggle(id(2));
        assert_eq!(state.summary().selected, [SelectionKey::Phenomenon(id(1))]);
        assert_eq!(state.focused(), Some(id(1)));
    }

    #[test]
    fn range_uses_display_order_and_reorder_changes_the_range() {
        let mut state = SelectionState::default();
        state.select_only(id(2));
        state.extend_range(id(4), &[id(1), id(2), id(3), id(4)]);
        assert_eq!(state.summary().count, 3);
        state.extend_range(id(4), &[id(4), id(3), id(2), id(1)]);
        assert_eq!(
            state.summary().selected,
            [
                SelectionKey::Phenomenon(id(2)),
                SelectionKey::Phenomenon(id(3)),
                SelectionKey::Phenomenon(id(4)),
            ]
        );
    }

    #[test]
    fn clear_and_reconcile_remove_stale_ids_and_anchors() {
        let mut state = SelectionState::default();
        state.select_only(id(1));
        state.toggle(id(2));
        state.reconcile(&[id(2)]);
        assert_eq!(state.summary().selected, [SelectionKey::Phenomenon(id(2))]);
        state.extend_range(id(3), &[id(2), id(3)]);
        assert_eq!(state.summary().count, 2);
        state.clear();
        assert_eq!(state.summary().count, 0);
        assert_eq!(state.focused(), None);
    }

    #[test]
    fn range_target_missing_from_current_list_does_not_create_stale_selection() {
        let mut state = SelectionState::default();
        state.select_only(id(1));
        state.extend_range(id(9), &[id(1), id(2)]);
        assert_eq!(state.summary().selected, [SelectionKey::Phenomenon(id(1))]);
    }
}
