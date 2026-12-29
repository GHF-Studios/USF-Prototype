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
    let (leading_rect, _) = content.allocate_exact_size(
        Vec2::new(crate::ui::menu::TOOLBAR_HEIGHT - HORIZONTAL_INSET, HEIGHT),
        Sense::hover(),
    );
    let mut leading = content.new_child(
        UiBuilder::new()
            .max_rect(leading_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    add_leading(&mut leading);
    let result = egui::MenuBar::new().ui(&mut content, add_contents).inner;

    result
}
