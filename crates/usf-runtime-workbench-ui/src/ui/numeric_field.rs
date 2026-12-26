//! Numeric drag fields that wrap the pointer at viewport edges while dragging.
use eframe::egui::{self, Id, Pos2, Response, Ui, Vec2};
use egui::emath::Numeric;
use std::ops::RangeInclusive;

#[derive(Clone, Copy, Default)]
struct DragState {
    last_position: Pos2,
    value_offset: f64,
    start_value: f64,
    relative_motion: bool,
}

pub struct WrappedDragValue<'a, N: Numeric> {
    value: &'a mut N,
    speed: f64,
    range: Option<RangeInclusive<N>>,
    max_decimals: Option<usize>,
    prefix: Option<String>,
}

impl<'a, N: Numeric> WrappedDragValue<'a, N> {
    pub fn new(value: &'a mut N) -> Self {
        Self {
            value,
            speed: if N::INTEGRAL { 0.25 } else { 1.0 },
            range: None,
            max_decimals: None,
            prefix: None,
        }
    }

    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.speed = speed.into();
        self
    }

    pub fn range<Num: Numeric>(mut self, range: RangeInclusive<Num>) -> Self {
        self.range = Some(N::from_f64(range.start().to_f64())..=N::from_f64(range.end().to_f64()));
        self
    }

    pub fn max_decimals(mut self, max_decimals: usize) -> Self {
        self.max_decimals = Some(max_decimals);
        self
    }

    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }
}

impl<N: Numeric> egui::Widget for WrappedDragValue<'_, N> {
    fn ui(self, ui: &mut Ui) -> Response {
        let value_before_widget = self.value.to_f64();
        let speed = self.speed;
        let range = self.range.clone();
        let mut drag_value = egui::DragValue::new(&mut *self.value).speed(speed);
        if let Some(range) = range.clone() {
            drag_value = drag_value.range(range);
        }
        if let Some(max_decimals) = self.max_decimals {
            drag_value = drag_value.max_decimals(max_decimals);
        }
        if let Some(prefix) = self.prefix {
            drag_value = drag_value.prefix(prefix);
        }
        let response = ui.add(drag_value);
        let id = response.id;

        if response.drag_started() {
            if let Some(position) = response.interact_pointer_pos() {
                let relative_motion = is_wayland();
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorGrab(if relative_motion {
                        egui::viewport::CursorGrab::Locked
                    } else {
                        egui::viewport::CursorGrab::Confined
                    }));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
                let delta = if relative_motion {
                    0.0
                } else {
                    f64::from(response.drag_delta().x - response.drag_delta().y)
                };
                let speed = drag_speed(ui, speed);
                ui.ctx().data_mut(|data| {
                    data.insert_temp(
                        id,
                        DragState {
                            last_position: position,
                            value_offset: delta * speed,
                            start_value: value_before_widget,
                            relative_motion,
                        },
                    );
                });
                set_value(
                    self.value,
                    value_before_widget,
                    delta * speed,
                    range.as_ref(),
                );
            }
        } else if response.dragged() {
            update_drag_value(ui, &response, id, self.value, speed, range.as_ref());
        }

        if response.drag_stopped() {
            let had_drag = ui.ctx().data_mut(|data| {
                let state = data.remove_temp::<DragState>(id);
                data.remove_temp::<f64>(id);
                state.is_some()
            });
            if had_drag {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorGrab(
                        egui::viewport::CursorGrab::None,
                    ));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
            }
        }
        response
    }
}

fn update_drag_value<N: Numeric>(
    ui: &Ui,
    response: &Response,
    id: Id,
    value: &mut N,
    speed: f64,
    range: Option<&RangeInclusive<N>>,
) {
    let Some(mut state) = ui.ctx().data_mut(|data| data.get_temp::<DragState>(id)) else {
        return;
    };
    let delta = if state.relative_motion {
        ui.input(|input| {
            input.raw.events.iter().fold(0.0, |sum, event| match event {
                egui::Event::MouseMoved(delta) => sum + f64::from(delta.x - delta.y),
                _ => sum,
            })
        }) / f64::from(ui.ctx().pixels_per_point())
    } else if let Some(position) = response.interact_pointer_pos() {
        let delta =
            f64::from((position.x - state.last_position.x) - (position.y - state.last_position.y));
        state.last_position = position;
        if let Some(wrap_to) = wrap_position(ui, position) {
            state.last_position = wrap_to;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CursorPosition(wrap_to));
        }
        delta
    } else {
        0.0
    };

    state.value_offset += delta * drag_speed(ui, speed);
    ui.ctx().data_mut(|data| {
        data.insert_temp(id, state);
        data.remove_temp::<f64>(id);
    });
    set_value(value, state.start_value, state.value_offset, range);
}

fn set_value<N: Numeric>(
    value: &mut N,
    start: f64,
    offset: f64,
    range: Option<&RangeInclusive<N>>,
) {
    let (min, max) = range.map_or_else(
        || {
            if N::INTEGRAL {
                (N::MIN.to_f64(), N::MAX.to_f64())
            } else {
                (f64::NEG_INFINITY, f64::INFINITY)
            }
        },
        |range| (range.start().to_f64(), range.end().to_f64()),
    );
    let next = start + offset;
    let next = if N::INTEGRAL { next.round() } else { next };
    *value = N::from_f64(next.clamp(min, max));
}

fn drag_speed(ui: &Ui, speed: f64) -> f64 {
    if ui.input(|input| input.modifiers.shift_only()) {
        speed / 10.0
    } else {
        speed
    }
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
