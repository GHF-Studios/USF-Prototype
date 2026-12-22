//! Workbench-owned selection. Core observation remains focused on one Phenomenon.
use std::collections::BTreeSet;
use usf_core::phenomenon::PhenomenonId;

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
