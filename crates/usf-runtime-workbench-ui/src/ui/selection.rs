//! Workbench-owned selection. Core observation remains focused on one Phenomenon.
use crate::runtime::{ObservationContext, UniverseSnapshot};
use eframe::egui;
use std::collections::BTreeSet;
use usf_core::{phenomenon::PhenomenonId, SemanticStateId};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionState {
    selected: BTreeSet<PhenomenonId>,
    anchor: Option<PhenomenonId>,
    focused: Option<PhenomenonId>,
    semantic_state: Option<SemanticStateId>,
}

/// Clear page selection and every observation identity derived from it.
pub fn clear(selection: &mut SelectionState, observation: &mut ObservationContext) {
    selection.clear();
    observation.selected_phenomenon = None;
    observation.selected_realization = None;
}

/// Shared workbench selection menu. Selection remains independent of camera
/// state; camera tracking consumes these selected identities.
pub fn draw_menu(
    ui: &mut egui::Ui,
    selection: &mut SelectionState,
    observation: &mut ObservationContext,
    snapshot: &UniverseSnapshot,
) {
    crate::ui::menu::toolbar(
        ui,
        "Selection",
        crate::ui::menu::ToolbarIcon::Selection,
        |ui| {
            let summary = selection.summary();
            if summary.count == 0 {
                ui.weak("No Phenomena selected");
            } else {
                ui.label(format!("Phenomena · {} selected", summary.count));
                if let Some(id) = observation.selected_phenomenon {
                    let label = snapshot
                        .phenomena
                        .iter()
                        .find(|item| item.id == id)
                        .map_or_else(
                            || format!("Phenomenon #{}", id.get()),
                            |item| item.name.clone(),
                        );
                    ui.weak(format!("Focus · {label}"));
                }
            }
            if let Some(id) = selection.semantic_state() {
                let label = snapshot
                    .semantic_states
                    .iter()
                    .find(|item| &item.id == id)
                    .map_or_else(
                        || id.as_str().to_owned(),
                        |item| format!("{} · {}", item.definition_id, id.as_str()),
                    );
                ui.label(format!("Semantic State · {label}"));
            } else {
                ui.weak("No Semantic State selected");
            }
            ui.separator();
            let has_selection = summary.count > 0 || selection.semantic_state().is_some();
            if ui
                .add_enabled(has_selection, egui::Button::new("Clear selection"))
                .clicked()
            {
                clear(selection, observation);
            }
        },
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionSummary {
    pub selected: Vec<PhenomenonId>,
    pub focused: Option<PhenomenonId>,
    pub count: usize,
}

impl SelectionState {
    pub fn semantic_state(&self) -> Option<&SemanticStateId> {
        self.semantic_state.as_ref()
    }

    pub fn select_semantic_state(&mut self, id: Option<SemanticStateId>) {
        self.semantic_state = id;
    }

    pub fn reconcile_semantic_state(&mut self, snapshot: &UniverseSnapshot) {
        if self
            .semantic_state
            .as_ref()
            .is_some_and(|id| !snapshot.semantic_states.iter().any(|state| &state.id == id))
        {
            self.semantic_state = None;
        }
    }

    pub fn summary(&self) -> SelectionSummary {
        let selected = self.selected.iter().copied().collect::<Vec<_>>();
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
