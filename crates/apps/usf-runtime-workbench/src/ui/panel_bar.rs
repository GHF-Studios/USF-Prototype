//! Shared fixed-height title and toolbar strip for workspace panes.
use eframe::egui::{self, Align, Layout, Sense, UiBuilder, Vec2};

const HEIGHT: f32 = 34.0;
const HORIZONTAL_INSET: f32 = 8.0;

pub fn show<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::hover());
    let content_rect = rect.shrink2(Vec2::new(HORIZONTAL_INSET, 0.0));
    let mut content = ui.new_child(
        UiBuilder::new()
            .max_rect(content_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let result = add_contents(&mut content);

    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
    result
}
