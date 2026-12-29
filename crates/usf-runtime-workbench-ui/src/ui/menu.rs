//! Menus that stay open while their controls are being adjusted.
use eframe::egui::{self, Id, IntoAtoms, Pos2, Rect};

pub const TOOLBAR_BUTTON_SIZE: f32 = 24.0;
pub const TOOLBAR_HEIGHT: f32 = 28.0;
pub const TOOLBAR_EDGE_INSET: i8 = 2;
pub const TOOLBAR_ITEM_SPACING: f32 = 3.0;

#[derive(Clone, Copy, Default)]
struct ToolbarMenuState {
    open_id: Option<Id>,
    trigger_rect: Option<Rect>,
    popup_rect: Option<Rect>,
    aim_origin: Option<Pos2>,
    previous_pointer: Option<Pos2>,
    pointer: Option<Pos2>,
    frame_time: f64,
}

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
    let state_id = ui.make_persistent_id("workbench_toolbar_menu_state");
    let mut state = ui.ctx().data(|data| {
        data.get_temp::<ToolbarMenuState>(state_id)
            .unwrap_or_default()
    });
    let pointer = ui.ctx().pointer_hover_pos();
    let frame_time = ui.input(|input| input.time);
    if state.frame_time != frame_time {
        state.previous_pointer = state.pointer;
        state.pointer = pointer;
        state.frame_time = frame_time;
    }

    let id = ui.next_auto_id();
    let response = ui.add(toolbar_button(state.open_id == Some(id)));
    let clicked = response.clicked();
    let aiming_at_popup = state.open_id.is_some_and(|open_id| open_id != id)
        && pointer.is_some_and(|current| moving_through_menu_aim(&state, current));

    let open_command = if clicked {
        if state.open_id == Some(id) {
            state.open_id = None;
            state.trigger_rect = None;
            state.popup_rect = None;
            state.aim_origin = None;
            Some(egui::SetOpenCommand::Bool(false))
        } else {
            state.open_id = Some(id);
            state.trigger_rect = Some(response.rect);
            state.popup_rect = None;
            state.aim_origin = pointer.or(Some(response.rect.center()));
            Some(egui::SetOpenCommand::Bool(true))
        }
    } else if response.hovered() && state.open_id.is_some() && state.open_id != Some(id) {
        if aiming_at_popup {
            Some(egui::SetOpenCommand::Bool(false))
        } else {
            state.open_id = Some(id);
            state.trigger_rect = Some(response.rect);
            state.popup_rect = None;
            state.aim_origin = pointer.or(Some(response.rect.center()));
            Some(egui::SetOpenCommand::Bool(true))
        }
    } else if state.open_id == Some(id) {
        None
    } else {
        Some(egui::SetOpenCommand::Bool(false))
    };

    let popup = egui::Popup::menu(&response)
        .open_memory(open_command)
        .close_behavior(config.close_behavior)
        .style(config.style.clone())
        .info(
            egui::UiStackInfo::new(egui::UiKind::Menu)
                .with_tag_value(egui::menu::MenuConfig::MENU_CONFIG_TAG, config),
        )
        .show(add_contents);
    if state.open_id == Some(id) {
        if let Some(popup) = &popup {
            state.trigger_rect = Some(response.rect);
            state.popup_rect = Some(popup.response.rect);
        } else {
            state.open_id = None;
            state.trigger_rect = None;
            state.popup_rect = None;
            state.aim_origin = None;
        }
    }
    ui.ctx().data_mut(|data| data.insert_temp(state_id, state));
    paint_icon(ui, response.rect, icon);
    response.on_hover_text(label);
}

fn moving_through_menu_aim(state: &ToolbarMenuState, current: Pos2) -> bool {
    let (Some(origin), Some(trigger), Some(popup), Some(previous)) = (
        state.aim_origin,
        state.trigger_rect,
        state.popup_rect,
        state.previous_pointer,
    ) else {
        return false;
    };
    if popup.contains(current) || trigger.contains(current) {
        return false;
    }
    let moving_toward_popup = if popup.center().y >= origin.y {
        current.y > previous.y
    } else {
        current.y < previous.y
    };
    if !moving_toward_popup {
        return false;
    }
    let (left, right) = if popup.center().y >= origin.y {
        (popup.left_top(), popup.right_top())
    } else {
        (popup.left_bottom(), popup.right_bottom())
    };
    point_in_triangle(current, origin, left, right)
}

fn point_in_triangle(point: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let cross = |first: Pos2, second: Pos2, third: Pos2| {
        (second.x - first.x) * (third.y - first.y) - (second.y - first.y) * (third.x - first.x)
    };
    let first = cross(a, b, point);
    let second = cross(b, c, point);
    let third = cross(c, a, point);
    (first >= 0.0 && second >= 0.0 && third >= 0.0)
        || (first <= 0.0 && second <= 0.0 && third <= 0.0)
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
