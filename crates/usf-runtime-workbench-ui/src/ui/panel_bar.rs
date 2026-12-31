//! Shared fixed-height toolbar strip for the workbench.
use eframe::egui::{self, Align, Layout, Sense, UiBuilder, Vec2};

const HEIGHT: f32 = crate::ui::menu::TOOLBAR_HEIGHT;
const HORIZONTAL_INSET: f32 = crate::ui::menu::TOOLBAR_EDGE_INSET as f32;

pub fn show<R>(
    ui: &mut egui::Ui,
    add_leading: impl FnOnce(&mut egui::Ui),
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::hover());
    let content_rect = rect.shrink2(Vec2::new(HORIZONTAL_INSET, 0.0));
    let mut content = ui.new_child(
        UiBuilder::new()
            .max_rect(content_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    content.spacing_mut().item_spacing.x = crate::ui::menu::TOOLBAR_ITEM_SPACING;
    // Let the leading controls claim the width they actually need. Some bars
    // put a scenario selector beside the logo; constraining that pair to one
    // icon-sized lane made the selector overlap the first toolbar control.
    content.horizontal(|ui| add_leading(ui));
    let result = add_contents(&mut content);

    result
}
