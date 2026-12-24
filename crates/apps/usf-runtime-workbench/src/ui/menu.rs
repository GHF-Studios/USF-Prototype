//! Menus that stay open while their controls are being adjusted.
use eframe::egui::{self, IntoAtoms};

#[derive(Clone, Copy)]
pub enum ToolbarIcon {
    Panes,
    View,
    Camera,
    Selection,
    Visualizations,
}

pub fn persistent<'a>(
    ui: &mut egui::Ui,
    label: impl IntoAtoms<'a>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let config = egui::menu::MenuConfig::default()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    if egui::menu::is_in_menu(ui) {
        egui::menu::SubMenuButton::new(label)
            .config(config)
            .ui(ui, add_contents);
    } else {
        egui::menu::MenuButton::new(label)
            .config(config)
            .ui(ui, add_contents);
    }
}

/// A persistent selection submenu for use inside menus. Unlike a `ComboBox`,
/// its choices remain part of the egui menu tree, so selecting one does not
/// look like a click outside an enclosing submenu.
pub fn selection<'a, T>(
    ui: &mut egui::Ui,
    selected_label: impl Into<String>,
    selected: &mut T,
    options: impl IntoIterator<Item = (T, &'a str)>,
) where
    T: Clone + PartialEq,
{
    persistent(ui, selected_label.into(), |ui| {
        for (value, label) in options {
            if ui.selectable_label(*selected == value, label).clicked() {
                *selected = value;
            }
        }
    });
}

/// A compact, text-labeled toolbar menu with a built-in vector icon. The icon
/// uses egui shapes so it does not depend on an installed symbol font.
pub fn toolbar(
    ui: &mut egui::Ui,
    label: &str,
    icon: ToolbarIcon,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let width = 38.0 + label.chars().count() as f32 * 7.0;
    let config = egui::menu::MenuConfig::default()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let (response, _) = egui::menu::MenuButton::from_button(
        egui::Button::new("").min_size(egui::vec2(width, 24.0)),
    )
    .config(config)
    .ui(ui, add_contents);
    let rect = response.rect;
    let painter = ui.painter();
    let color = ui.visuals().text_color();
    let stroke = egui::Stroke::new(1.4, color);
    let center = egui::pos2(rect.left() + 14.0, rect.center().y);
    let icon_rect = egui::Rect::from_center_size(center, egui::vec2(16.0, 16.0));
    match icon {
        ToolbarIcon::Panes => {
            painter.rect_stroke(icon_rect, 2.0, stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    egui::pos2(center.x, icon_rect.top()),
                    egui::pos2(center.x, icon_rect.bottom()),
                ],
                stroke,
            );
        }
        ToolbarIcon::View => {
            painter.rect_stroke(
                icon_rect.shrink2(egui::vec2(1.0, 3.0)),
                3.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(center, 3.0, stroke);
            painter.line_segment(
                [
                    egui::pos2(center.x - 4.0, icon_rect.top() + 1.0),
                    egui::pos2(center.x + 1.0, icon_rect.top() + 1.0),
                ],
                stroke,
            );
        }
        ToolbarIcon::Camera => {
            painter.circle_stroke(center, 5.0, stroke);
            painter.circle_filled(center, 1.8, color);
            painter.line_segment(
                [
                    egui::pos2(center.x, icon_rect.top()),
                    egui::pos2(center.x, center.y - 5.0),
                ],
                stroke,
            );
        }
        ToolbarIcon::Selection => {
            let corners = [
                icon_rect.left_top(),
                icon_rect.right_top(),
                icon_rect.right_bottom(),
                icon_rect.left_bottom(),
            ];
            for corner in corners {
                painter.circle_filled(corner, 1.8, color);
            }
            painter.rect_stroke(icon_rect.shrink(2.0), 1.0, stroke, egui::StrokeKind::Inside);
        }
        ToolbarIcon::Visualizations => {
            let points = [
                egui::pos2(icon_rect.left() + 3.0, icon_rect.bottom() - 3.0),
                egui::pos2(center.x, icon_rect.top() + 3.0),
                egui::pos2(icon_rect.right() - 3.0, center.y + 2.0),
            ];
            for segment in points.windows(2) {
                painter.line_segment([segment[0], segment[1]], stroke);
            }
            for point in points {
                painter.circle_filled(point, 2.0, color);
            }
        }
    }
    painter.text(
        egui::pos2(rect.left() + 27.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.0),
        color,
    );
    response.on_hover_text(label);
}
