//! Menus that stay open while their controls are being adjusted.
use eframe::egui::{self, IntoAtoms};

pub const TOOLBAR_BUTTON_SIZE: f32 = 24.0;
pub const TOOLBAR_HEIGHT: f32 = 28.0;
pub const TOOLBAR_EDGE_INSET: i8 = 2;
pub const TOOLBAR_ITEM_SPACING: f32 = 3.0;

#[derive(Clone, Copy)]
pub enum ToolbarIcon {
    Usf,
    Universe,
    Scenario,
    Scales,
    Mechanisms,
    Fields,
    Phenomena,
    SemanticState,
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
    let (response, _) = egui::menu::MenuButton::from_button(toolbar_button(false))
        .config(config)
        .ui(ui, add_contents);
    paint_icon(ui, response.rect, icon);
    response.on_hover_text(label);
}

pub fn icon_button(ui: &mut egui::Ui, label: &str, icon: ToolbarIcon) -> egui::Response {
    let response = ui.add(toolbar_button(false));
    paint_icon(ui, response.rect, icon);
    response.on_hover_text(label)
}

pub fn toggle_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: ToolbarIcon,
    selected: bool,
) -> egui::Response {
    let response = ui.add(toolbar_button(selected));
    paint_icon(ui, response.rect, icon);
    response.on_hover_text(label)
}

fn toolbar_button(selected: bool) -> egui::Button<'static> {
    egui::Button::new("")
        .selected(selected)
        .frame(true)
        .min_size(egui::vec2(TOOLBAR_BUTTON_SIZE, TOOLBAR_BUTTON_SIZE))
}

fn paint_icon(ui: &egui::Ui, rect: egui::Rect, icon: ToolbarIcon) {
    let painter = ui.painter();
    let color = ui.visuals().text_color();
    let stroke = egui::Stroke::new(1.4, color);
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
    let center = icon_rect.center();
    match icon {
        ToolbarIcon::Usf => {
            painter.circle_stroke(center, 6.8, stroke);
            painter.line_segment(
                [
                    center + egui::vec2(-4.3, 4.3),
                    center + egui::vec2(4.3, -4.3),
                ],
                stroke,
            );
            painter.circle_filled(center + egui::vec2(3.8, -3.8), 1.8, color);
        }
        ToolbarIcon::Universe => {
            let radius = icon_rect.width().min(icon_rect.height()) * 0.36;
            painter.circle_stroke(center, radius, stroke);
            painter.circle_filled(center, radius * 0.22, color);
            painter.circle_filled(
                center + egui::vec2(radius * 0.82, -radius * 0.48),
                radius * 0.15,
                color,
            );
        }
        ToolbarIcon::Scenario => {
            let back = icon_rect.translate(egui::vec2(-2.0, -2.0)).shrink(2.0);
            let front = icon_rect.translate(egui::vec2(2.0, 2.0)).shrink(2.0);
            painter.rect_stroke(back, 1.5, stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(front, 1.5, stroke, egui::StrokeKind::Inside);
        }
        ToolbarIcon::Scales => {
            let radius = icon_rect.width().min(icon_rect.height()) * 0.36;
            for (index, width) in [0.55, 0.82, 1.0].into_iter().enumerate() {
                let half = radius * width;
                let y = center.y + (index as f32 - 1.0) * radius * 0.62;
                painter.line_segment(
                    [
                        egui::pos2(center.x - half, y),
                        egui::pos2(center.x + half, y),
                    ],
                    stroke,
                );
            }
        }
        ToolbarIcon::Mechanisms => {
            let radius = icon_rect.width().min(icon_rect.height()) * 0.13;
            let nodes = [
                center + egui::vec2(-4.3, -3.2),
                center + egui::vec2(4.0, -3.2),
                center + egui::vec2(-0.2, 4.0),
            ];
            painter.line_segment([nodes[0], nodes[1]], stroke);
            painter.line_segment([nodes[0], nodes[2]], stroke);
            painter.line_segment([nodes[1], nodes[2]], stroke);
            for node in nodes {
                painter.circle_filled(node, radius, color);
            }
        }
        ToolbarIcon::Fields => {
            let radius = icon_rect.width().min(icon_rect.height()) * 0.36;
            let gap = radius * 0.18;
            let cell = (radius * 2.0 - gap * 2.0) / 3.0;
            for row in 0..3 {
                for column in 0..3 {
                    let min = egui::pos2(
                        center.x - radius + column as f32 * (cell + gap),
                        center.y - radius + row as f32 * (cell + gap),
                    );
                    painter.rect_stroke(
                        egui::Rect::from_min_size(min, egui::vec2(cell, cell)),
                        1.0,
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        ToolbarIcon::Phenomena => {
            let radius = icon_rect.width().min(icon_rect.height()) * 0.36;
            let left = center + egui::vec2(-radius * 0.72, radius * 0.55);
            let top = center + egui::vec2(0.0, -radius * 0.72);
            let right = center + egui::vec2(radius * 0.72, radius * 0.55);
            painter.line_segment([left, top], stroke);
            painter.line_segment([top, right], stroke);
            painter.line_segment([right, left], stroke);
            for point in [left, top, right] {
                painter.circle_filled(point, radius * 0.2, color);
            }
        }
        ToolbarIcon::SemanticState => {
            let radius = icon_rect.width().min(icon_rect.height()) * 0.36;
            painter.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(radius * 1.55, radius * 1.55)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    center + egui::vec2(-radius * 0.42, 0.0),
                    center + egui::vec2(radius * 0.42, 0.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + egui::vec2(0.0, -radius * 0.42),
                    center + egui::vec2(0.0, radius * 0.42),
                ],
                stroke,
            );
        }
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
