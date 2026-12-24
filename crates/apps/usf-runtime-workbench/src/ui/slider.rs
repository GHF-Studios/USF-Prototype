//! Reusable workbench slider with unbounded pointer travel while dragging.
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use egui::emath::Numeric;
use std::ops::RangeInclusive;

#[derive(Clone, Copy)]
struct DragState {
    last_position: Pos2,
    relative_motion: bool,
}

pub struct InfiniteSlider<'a, N: Numeric> {
    value: &'a mut N,
    range: RangeInclusive<N>,
    label: String,
    logarithmic: bool,
}

impl<'a, N: Numeric> InfiniteSlider<'a, N> {
    pub fn new(value: &'a mut N, range: RangeInclusive<N>) -> Self {
        Self {
            value,
            range,
            label: String::new(),
            logarithmic: false,
        }
    }

    pub fn text(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn logarithmic(mut self, logarithmic: bool) -> Self {
        self.logarithmic = logarithmic;
        self
    }
}

impl<N: Numeric> egui::Widget for InfiniteSlider<'_, N> {
    fn ui(self, ui: &mut Ui) -> Response {
        let min = self.range.start().to_f64();
        let max = self.range.end().to_f64();
        let logarithmic = self.logarithmic && min > 0.0 && max > min;
        let available_width = ui.available_width();
        let width = if available_width.is_finite() {
            available_width.max(100.0)
        } else {
            220.0
        };
        let height = ui.spacing().interact_size.y;
        let (rect, allocation) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let label_width = (width * 0.35).clamp(36.0, 76.0);
        let value_width = (width * 0.24).clamp(34.0, 54.0);
        let label_rect = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.left() + label_width, rect.bottom()),
        );
        let value_rect =
            Rect::from_min_max(Pos2::new(rect.right() - value_width, rect.top()), rect.max);
        let track = Rect::from_min_max(
            Pos2::new(label_rect.right() + 5.0, rect.center().y - 2.0),
            Pos2::new(value_rect.left() - 7.0, rect.center().y + 2.0),
        );
        let track = track.expand2(Vec2::new(0.0, 8.0));
        // Reuse the reserved widget's ID for the smaller interactive track. Calling
        // `next_auto_id` here would leave that ID unconsumed, so the next widget
        // after the slider would receive it too.
        let response = ui.interact(track, allocation.id, Sense::click_and_drag());
        let id = response.id;

        if response.drag_started() {
            if let Some(position) = response.interact_pointer_pos() {
                *self.value = N::from_f64(value_at(position.x, track, min, max, logarithmic));
                let relative_motion = is_wayland();
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorGrab(if relative_motion {
                        egui::viewport::CursorGrab::Locked
                    } else {
                        egui::viewport::CursorGrab::Confined
                    }));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
                ui.ctx().data_mut(|data| {
                    data.insert_temp(
                        id,
                        DragState {
                            last_position: position,
                            relative_motion,
                        },
                    )
                });
            }
        }
        if response.dragged() {
            drag_slider(ui, &response, id, self.value, min, max, logarithmic, track);
        }
        if response.clicked() && !response.dragged() {
            if let Some(position) = response.interact_pointer_pos() {
                *self.value = N::from_f64(value_at(position.x, track, min, max, logarithmic));
            }
        }
        if response.drag_stopped() {
            let state = ui.ctx().data_mut(|data| {
                let state = data.get_temp::<DragState>(id);
                data.remove::<DragState>(id);
                state
            });
            if state.is_some() {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorGrab(
                        egui::viewport::CursorGrab::None,
                    ));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
            }
        }
        if response.has_focus() {
            let (decrease, increase) = ui.input(|input| {
                (
                    input.key_pressed(egui::Key::ArrowLeft)
                        || input.key_pressed(egui::Key::ArrowDown),
                    input.key_pressed(egui::Key::ArrowRight)
                        || input.key_pressed(egui::Key::ArrowUp),
                )
            });
            if decrease || increase {
                let direction = if increase { 1.0 } else { -1.0 };
                let current = self.value.to_f64();
                let next = if logarithmic {
                    current * (max / min).powf(direction / 100.0)
                } else {
                    current + (max - min) * direction / 100.0
                };
                *self.value = N::from_f64(next.clamp(min, max));
            }
        }

        let visuals = ui.style().interact(&response);
        let painter = ui.painter();
        painter.text(
            label_rect.left_center(),
            Align2::LEFT_CENTER,
            &self.label,
            ui.style().text_styles[&egui::TextStyle::Body].clone(),
            ui.visuals().text_color(),
        );
        painter.rect_filled(track, 2.0, ui.visuals().widgets.inactive.bg_fill);
        let fraction = fraction(self.value.to_f64(), min, max, logarithmic);
        let knob_x = egui::lerp(track.left()..=track.right(), fraction as f32);
        let filled = Rect::from_min_max(track.min, Pos2::new(knob_x, track.bottom()));
        painter.rect_filled(filled, 2.0, ui.visuals().selection.bg_fill);
        painter.circle_filled(
            Pos2::new(knob_x, track.center().y),
            6.0,
            if response.dragged() || response.hovered() {
                visuals.fg_stroke.color
            } else {
                ui.visuals().widgets.inactive.fg_stroke.color
            },
        );
        painter.circle_stroke(
            Pos2::new(knob_x, track.center().y),
            6.0,
            Stroke::new(1.0, Color32::from_black_alpha(90)),
        );
        painter.text(
            value_rect.right_center(),
            Align2::RIGHT_CENTER,
            format!("{:.3}", self.value.to_f64()),
            ui.style().text_styles[&egui::TextStyle::Small].clone(),
            ui.visuals().weak_text_color(),
        );
        response
    }
}

fn drag_slider<N: Numeric>(
    ui: &Ui,
    response: &Response,
    id: Id,
    value: &mut N,
    min: f64,
    max: f64,
    logarithmic: bool,
    track: Rect,
) {
    let Some(mut state) = ui.ctx().data_mut(|data| data.get_temp::<DragState>(id)) else {
        return;
    };
    let pointer = response.interact_pointer_pos();
    let relative_delta = if state.relative_motion {
        ui.input(|input| {
            input.raw.events.iter().fold(0.0, |sum, event| match event {
                egui::Event::MouseMoved(delta) => sum + f64::from(delta.x),
                _ => sum,
            })
        }) / f64::from(ui.ctx().pixels_per_point())
    } else {
        0.0
    };
    let pointer_delta = if let Some(pointer) = pointer {
        let delta = f64::from(pointer.x - state.last_position.x);
        state.last_position = pointer;
        delta
    } else {
        0.0
    };
    let delta_x = if relative_delta != 0.0 {
        relative_delta
    } else {
        pointer_delta
    };
    let pointer_fallback = state.relative_motion && relative_delta == 0.0 && pointer_delta != 0.0;
    if delta_x != 0.0 {
        let fraction_delta = delta_x / f64::from(track.width().max(1.0));
        let current = value.to_f64();
        let next = if logarithmic {
            current * (max / min).powf(fraction_delta)
        } else {
            current + fraction_delta * (max - min)
        };
        *value = N::from_f64(next.clamp(min, max));
    }

    if !state.relative_motion || pointer_fallback {
        if let Some(pointer) = pointer {
            if let Some(wrap_to) = wrap_position(ui, pointer) {
                state.last_position = wrap_to;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorPosition(wrap_to));
            }
        }
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, state));
}

fn value_at(x: f32, track: Rect, min: f64, max: f64, logarithmic: bool) -> f64 {
    let fraction = (f64::from((x - track.left()) / track.width().max(1.0))).clamp(0.0, 1.0);
    if logarithmic {
        min * (max / min).powf(fraction)
    } else {
        min + (max - min) * fraction
    }
}

fn fraction(value: f64, min: f64, max: f64, logarithmic: bool) -> f64 {
    if logarithmic {
        (value.max(min) / min).ln() / (max / min).ln()
    } else {
        (value - min) / (max - min)
    }
    .clamp(0.0, 1.0)
}

fn wrap_position(ui: &Ui, pointer: Pos2) -> Option<Pos2> {
    let size = ui.ctx().input(|input| {
        input
            .viewport()
            .inner_rect
            .map(|rect| rect.size())
            .or_else(|| input.raw.screen_rect.map(|rect| rect.size()))
            .unwrap_or(Vec2::ZERO)
    });
    if size.x < 32.0 || size.y < 32.0 {
        return None;
    }
    const EDGE: f32 = 8.0;
    const OFFSET: f32 = 16.0;
    let x = if pointer.x <= EDGE {
        Some((size.x - OFFSET).max(EDGE))
    } else if pointer.x >= size.x - EDGE {
        Some(OFFSET.min(size.x - EDGE))
    } else {
        None
    };
    let y = if pointer.y <= EDGE {
        Some((size.y - OFFSET).max(EDGE))
    } else if pointer.y >= size.y - EDGE {
        Some(OFFSET.min(size.y - EDGE))
    } else {
        None
    };
    (x.is_some() || y.is_some()).then(|| Pos2::new(x.unwrap_or(pointer.x), y.unwrap_or(pointer.y)))
}

fn is_wayland() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some()
}
