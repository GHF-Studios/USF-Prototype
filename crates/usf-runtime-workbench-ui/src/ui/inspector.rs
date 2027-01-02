//! Shared shell and disclosure controls for runtime inspectors.
use egui;
use std::{fmt::Debug, hash::Hash};

/// A consistently titled, bounded inspector body. Page code owns the inspected
/// data; this module owns only the panel's presentation and scrolling.
pub fn show<R>(
    ui: &mut egui::Ui,
    id: &'static str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show(ui, |ui| {
            let result = add_contents(ui);
            section(ui, "Rendering diagnostics", false, |ui| {
                ui.monospace(
                    crate::ui::visualization::representations::surface_renderer_diagnostic(
                        ui.ctx(),
                    ),
                );
            });
            result
        })
        .inner
}

/// A named layer of inspector details, open when the information is likely to
/// be acted on and tucked away when it is supporting context.
pub fn section(
    ui: &mut egui::Ui,
    title: impl Into<egui::WidgetText>,
    default_open: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::CollapsingHeader::new(title)
        .default_open(default_open)
        .show(ui, add_contents);
}

/// A compact, aligned property table for component-like inspector sections.
pub fn properties(ui: &mut egui::Ui, id: impl Hash + Debug, add_rows: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id)
        .num_columns(2)
        .striped(true)
        .show(ui, add_rows);
}

/// Draw the name and contextual type information for one property. The caller
/// supplies the editable or read-only control in the value column.
pub fn property(
    ui: &mut egui::Ui,
    name: &str,
    rust_type: Option<&str>,
    description: Option<&str>,
    add_value: impl FnOnce(&mut egui::Ui),
) {
    let label = ui.label(name);
    if rust_type.is_some() || description.is_some() {
        let details = match (rust_type, description.filter(|text| !text.is_empty())) {
            (Some(rust_type), Some(description)) => format!("{rust_type}\n{description}"),
            (Some(rust_type), None) => rust_type.to_owned(),
            (None, Some(description)) => description.to_owned(),
            (None, None) => String::new(),
        };
        label.on_hover_text(details);
    }
    add_value(ui);
    ui.end_row();
}
