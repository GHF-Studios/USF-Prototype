use crate::runtime::{
    DefinitionInventory, ObservationContext, PhenomenonSnapshot, RuntimeCommand, ScaleSelection,
    UniverseSnapshot,
};
use crate::ui::{action_feedback::ActionFeedback, selection::SelectionState};
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet};
use usf_core::phenomenon::PhenomenonId;

#[derive(Clone, Debug, PartialEq, Eq)]
struct DisplayRow {
    index: usize,
    depth: usize,
    diagnostic: Option<String>,
}

#[derive(Default)]
pub(super) struct State {
    filter: String,
    apply_feedback: ActionFeedback,
}

impl State {
    pub(super) fn clear_feedback(&mut self) {
        self.apply_feedback.clear();
    }

    pub(super) fn record_apply_results(
        &mut self,
        results: impl IntoIterator<Item = Result<(), String>>,
    ) {
        self.apply_feedback.record(results);
    }
}

fn matches_filter(item: &PhenomenonSnapshot, filter: &str) -> bool {
    filter.is_empty()
        || item.name.to_lowercase().contains(&filter.to_lowercase())
        || item.kind.to_lowercase().contains(&filter.to_lowercase())
        || item.id.get().to_string().contains(filter)
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    inventory: &DefinitionInventory,
    snapshot: &UniverseSnapshot,
    observation: &mut ObservationContext,
    selection: &mut SelectionState,
    pending: &mut Vec<RuntimeCommand>,
    state: &mut State,
) {
    let rows = rows(&snapshot.phenomena);
    ui.vertical(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width(ui.available_width().min(270.0));
            let browser = crate::ui::browser::Browser::new("phenomena_hierarchy");
            draw_selection_toolbar(ui, snapshot, selection, pending);
            state.apply_feedback.draw(ui, "change");
            ui.label(
                "Display associations supplied by this POC. They do not assert generative parentage.",
            );
            ui.horizontal(|ui| {
                ui.label("Filter");
                ui.text_edit_singleline(&mut state.filter);
            });
            browser.scroll(ui, |ui| {
                let mut duplicate_manifestations = BTreeMap::<(PhenomenonId, String), usize>::new();
                let mut showed_unattached_group = false;
                for item in &snapshot.phenomena {
                    *duplicate_manifestations
                        .entry((item.id, item.scale.clone()))
                        .or_default() += 1;
                }
                let mut displayed = Vec::new();
                for row in &rows {
                    let item = &snapshot.phenomena[row.index];
                    if matches_filter(item, &state.filter) && !displayed.contains(&item.id) {
                        displayed.push(item.id);
                    }
                }
                for row in &rows {
                    let item = &snapshot.phenomena[row.index];
                    if !matches_filter(item, &state.filter) {
                        continue;
                    }
                    if row.diagnostic.as_deref() == Some("unattached / cyclic associations")
                        && !showed_unattached_group
                    {
                        showed_unattached_group = true;
                        ui.strong("Unattached / cyclic associations");
                    }
                    let duplicate = duplicate_manifestations
                        .get(&(item.id, item.scale.clone()))
                        .copied()
                        .unwrap_or_default()
                        > 1;
                    let kind = item
                        .type_id
                        .as_deref()
                        .and_then(|id| inventory.phenomenon_types.iter().find(|ty| ty.id == id))
                        .map_or(item.kind.as_str(), |ty| ty.name.as_str());
                    let scale_label = observation
                        .scale
                        .is_all()
                        .then(|| format!(" · S{}", item.scale))
                        .unwrap_or_default();
                    let label = format!(
                        "{}{} · {} · #{}{}{}",
                        item.name,
                        scale_label,
                        kind,
                        item.id.get(),
                        if duplicate { " ⚠ duplicate manifestation" } else { "" },
                        row.diagnostic
                            .as_deref()
                            .map_or_else(String::new, |reason| format!(" · {reason}"))
                    );
                    ui.horizontal(|ui| {
                        ui.add_space(row.depth as f32 * 12.0);
                        let response = ui.selectable_label(selection.contains(item.id), label);
                        if response.clicked() {
                            let modifiers = ui.input(|input| input.modifiers);
                            if modifiers.shift {
                                selection.extend_range(item.id, &displayed);
                            } else if modifiers.command || modifiers.ctrl {
                                selection.toggle(item.id);
                            } else {
                                selection.select_only(item.id);
                            }
                            observation.selected_phenomenon = selection.focused();
                            observation.scale = ScaleSelection::Specific(item.scale.clone());
                        }
                    });
                }
                if snapshot.phenomena.is_empty() {
                    ui.weak("No Phenomena are exposed by this snapshot.");
                }
                if rows.iter().any(|row| row.diagnostic.is_some()) {
                    ui.separator();
                    ui.colored_label(
                        egui::Color32::YELLOW,
                        "Association diagnostics are display-only; records are shown once without rewriting IDs or parents.",
                    );
                }
            });
        });
    });
}

fn draw_selection_toolbar(
    ui: &mut egui::Ui,
    snapshot: &UniverseSnapshot,
    selection: &mut SelectionState,
    pending: &mut Vec<RuntimeCommand>,
) {
    let summary = selection.summary();
    let removable = summary
        .selected
        .iter()
        .filter(|id| {
            snapshot
                .phenomena
                .iter()
                .any(|item| item.id == **id && item.type_id.is_some())
        })
        .copied()
        .collect::<Vec<_>>();
    ui.horizontal(|ui| {
        ui.label(format!("{} selected", summary.count));
        if !removable.is_empty()
            && ui
                .button(format!("Remove {} selected", removable.len()))
                .clicked()
        {
            pending.extend(
                removable
                    .into_iter()
                    .map(|phenomenon_id| RuntimeCommand::RemovePhenomenon { phenomenon_id }),
            );
        }
        if summary.count > 1 {
            ui.weak("Ctrl/Cmd-click toggles · Shift-click extends the visible range");
        }
    });
}

/// Emit each source row once, even with duplicate IDs, missing parents,
/// self-links, or association cycles.
fn rows(items: &[PhenomenonSnapshot]) -> Vec<DisplayRow> {
    let known: BTreeSet<_> = items
        .iter()
        .map(|item| (item.id, item.scale.clone()))
        .collect();
    let counts = items.iter().fold(
        BTreeMap::<(PhenomenonId, String), usize>::new(),
        |mut acc, item| {
            *acc.entry((item.id, item.scale.clone())).or_default() += 1;
            acc
        },
    );
    let children = |parent: (PhenomenonId, String)| {
        items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.parent_id == Some(parent.0) && item.scale == parent.1)
            .map(|(index, _)| index)
            .collect::<Vec<_>>()
    };
    let mut emitted = BTreeSet::new();
    let mut rows = Vec::with_capacity(items.len());

    fn visit(
        index: usize,
        depth: usize,
        diagnostic: Option<String>,
        items: &[PhenomenonSnapshot],
        children: &impl Fn((PhenomenonId, String)) -> Vec<usize>,
        counts: &BTreeMap<(PhenomenonId, String), usize>,
        emitted: &mut BTreeSet<usize>,
        rows: &mut Vec<DisplayRow>,
    ) {
        if !emitted.insert(index) {
            return;
        }
        let item = &items[index];
        let duplicate = counts
            .get(&(item.id, item.scale.clone()))
            .copied()
            .unwrap_or_default()
            > 1;
        rows.push(DisplayRow {
            index,
            depth,
            diagnostic: if duplicate {
                Some(format!(
                    "duplicate manifestation #{}@S{}",
                    item.id.get(),
                    item.scale
                ))
            } else {
                diagnostic
            },
        });
        for child in children((item.id, item.scale.clone())) {
            visit(
                child,
                depth + 1,
                None,
                items,
                children,
                counts,
                emitted,
                rows,
            );
        }
    }

    for (index, item) in items.iter().enumerate() {
        if item.parent_id.is_none()
            || item
                .parent_id
                .is_some_and(|parent| !known.contains(&(parent, item.scale.clone())))
        {
            let diagnostic = item
                .parent_id
                .filter(|parent| !known.contains(&(*parent, item.scale.clone())))
                .map(|parent| format!("missing parent #{}", parent.get()));
            visit(
                index,
                0,
                diagnostic,
                items,
                &children,
                &counts,
                &mut emitted,
                &mut rows,
            );
        }
    }
    for index in 0..items.len() {
        if !emitted.contains(&index) {
            visit(
                index,
                0,
                Some("unattached / cyclic associations".into()),
                items,
                &children,
                &counts,
                &mut emitted,
                &mut rows,
            );
        }
    }
    rows
}
