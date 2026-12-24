//! Menus that stay open while their controls are being adjusted.
use eframe::egui::{self, IntoAtoms};

pub const TOOLBAR_BUTTON_SIZE: f32 = 24.0;

#[derive(Clone, Copy)]
pub enum ToolbarIcon {
    Browser,
    Inspector,
    View,
    Camera,
    Selection,
    Visualizations,
    Run,
    Pause,
    Step,
    Reset,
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

/// A compact icon-only toolbar menu. The label is available on hover, and the
/// icon is drawn with egui shapes so it does not depend on a symbol font.
pub fn toolbar(
    ui: &mut egui::Ui,
    label: &str,
    icon: ToolbarIcon,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let config = egui::menu::MenuConfig::default()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let (response, _) = egui::menu::MenuButton::from_button(
        egui::Button::new("").min_size(egui::vec2(TOOLBAR_BUTTON_SIZE, TOOLBAR_BUTTON_SIZE)),
    )
    .config(config)
    .ui(ui, add_contents);
    paint_icon(ui, response.rect, icon);
    response.on_hover_text(label);
}

pub fn icon_button(ui: &mut egui::Ui, label: &str, icon: ToolbarIcon) -> egui::Response {
    let response = ui
        .add(egui::Button::new("").min_size(egui::vec2(TOOLBAR_BUTTON_SIZE, TOOLBAR_BUTTON_SIZE)));
    paint_icon(ui, response.rect, icon);
    response.on_hover_text(label)
}

pub fn toggle_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: ToolbarIcon,
    selected: bool,
) -> egui::Response {
    let response = ui.add(
        egui::Button::selectable(selected, "")
            .min_size(egui::vec2(TOOLBAR_BUTTON_SIZE, TOOLBAR_BUTTON_SIZE)),
    );
    paint_icon(ui, response.rect, icon);
    response.on_hover_text(label)
}

fn paint_icon(ui: &egui::Ui, rect: egui::Rect, icon: ToolbarIcon) {
    let painter = ui.painter();
    let color = ui.visuals().text_color();
    let stroke = egui::Stroke::new(1.4, color);
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
    let center = icon_rect.center();
    match icon {
        ToolbarIcon::Browser => {
            painter.rect_stroke(icon_rect, 2.0, stroke, egui::StrokeKind::Inside);
            for y in [-3.0, 0.0, 3.0] {
                painter.line_segment(
                    [
                        egui::pos2(icon_rect.left() + 3.0, center.y + y),
                        egui::pos2(icon_rect.right() - 3.0, center.y + y),
                    ],
                    stroke,
                );
            }
        }
        ToolbarIcon::Inspector => {
            painter.rect_stroke(icon_rect, 2.0, stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    egui::pos2(icon_rect.left() + 4.0, icon_rect.top() + 4.0),
                    egui::pos2(icon_rect.left() + 4.0, icon_rect.bottom() - 4.0),
                ],
                stroke,
            );
            for y in [-3.0, 1.0, 5.0] {
                painter.line_segment(
                    [
                        egui::pos2(icon_rect.left() + 7.0, center.y + y),
                        egui::pos2(icon_rect.right() - 2.0, center.y + y),
                    ],
                    stroke,
                );
            }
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
        ToolbarIcon::Run => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(icon_rect.left() + 4.0, icon_rect.top() + 2.0),
                    egui::pos2(icon_rect.right() - 2.0, center.y),
                    egui::pos2(icon_rect.left() + 4.0, icon_rect.bottom() - 2.0),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        ToolbarIcon::Pause => {
            for x in [icon_rect.left() + 4.0, icon_rect.left() + 9.0] {
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(x, icon_rect.top() + 2.0),
                        egui::vec2(3.0, 11.0),
                    ),
                    1.0,
                    color,
                );
            }
        }
        ToolbarIcon::Step => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(icon_rect.left() + 2.0, icon_rect.top() + 2.0),
                    egui::pos2(center.x + 2.0, center.y),
                    egui::pos2(icon_rect.left() + 2.0, icon_rect.bottom() - 2.0),
                ],
                color,
                egui::Stroke::NONE,
            ));
            painter.line_segment(
                [
                    egui::pos2(icon_rect.right() - 2.0, icon_rect.top() + 2.0),
                    egui::pos2(icon_rect.right() - 2.0, icon_rect.bottom() - 2.0),
                ],
                stroke,
            );
        }
        ToolbarIcon::Reset => {
            painter.circle_stroke(center, 5.5, stroke);
            painter.line_segment(
                [
                    egui::pos2(center.x, center.y),
                    egui::pos2(center.x + 3.5, center.y - 3.5),
                ],
                stroke,
            );
            painter.circle_filled(center, 1.2, color);
        }
    }
}
