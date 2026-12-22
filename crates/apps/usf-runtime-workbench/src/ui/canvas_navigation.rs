//! Camera-only pointer navigation shared by runtime workbench canvases.
use crate::ui::viewport::{screen_delta_to_world, ViewMode, ViewState};
use eframe::egui::{PointerButton, Rect, Response, Ui, Vec2};

const ORBIT_RADIANS_PER_PIXEL: f64 = 0.01;
const ZOOM_PER_SCROLL_POINT: f64 = 0.0015;
const MIN_ZOOM: f64 = 0.01;
const MAX_ZOOM: f64 = 1.0e6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraDrag {
    Pan,
    Orbit,
}

/// Apply pointer navigation to the viewport camera only. Data providers,
/// observation locations, and representation settings are not inputs here.
pub fn apply_camera_input(
    view: &mut ViewState,
    rect: Rect,
    drag: Vec2,
    operation: CameraDrag,
    scroll_y: f32,
) {
    if drag.x.is_finite() && drag.y.is_finite() {
        if operation == CameraDrag::Orbit && view.mode == ViewMode::Perspective {
            view.yaw -= drag.x as f64 * ORBIT_RADIANS_PER_PIXEL;
            view.pitch = (view.pitch + drag.y as f64 * ORBIT_RADIANS_PER_PIXEL).clamp(-1.5, 1.5);
        } else {
            let world_delta = screen_delta_to_world(drag, view, rect);
            for (center, delta) in view.center.iter_mut().zip(world_delta) {
                *center -= delta;
            }
        }
    }

    if scroll_y.is_finite() && scroll_y != 0.0 {
        let zoom = (-scroll_y as f64 * ZOOM_PER_SCROLL_POINT).exp();
        match view.mode {
            ViewMode::Perspective => {
                view.distance = (view.distance * zoom).clamp(MIN_ZOOM, MAX_ZOOM)
            }
            ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => {
                view.range = (view.range * zoom).clamp(MIN_ZOOM, MAX_ZOOM)
            }
        }
    }
}

/// Bind conventional canvas gestures: left-drag pans a 2D view or orbits 3D;
/// right/middle-drag pans; wheel zooms while the pointer is over the canvas.
pub fn handle_canvas(ui: &Ui, response: &Response, rect: Rect, view: &mut ViewState) {
    response.clone().on_hover_text(
        "Left drag pans a 2D view or orbits 3D · right/middle drag pans · Ctrl/Command + wheel zooms",
    );
    let (drag, operation) = if response.dragged_by(PointerButton::Middle)
        || response.dragged_by(PointerButton::Secondary)
    {
        (response.drag_delta(), CameraDrag::Pan)
    } else if response.dragged_by(PointerButton::Primary) {
        let operation = if view.mode == ViewMode::Perspective {
            CameraDrag::Orbit
        } else {
            CameraDrag::Pan
        };
        (response.drag_delta(), operation)
    } else {
        (Vec2::ZERO, CameraDrag::Pan)
    };
    let scroll_y = if response.hovered() {
        ui.input(|input| {
            if input.modifiers.ctrl || input.modifiers.command {
                input.smooth_scroll_delta.y
            } else {
                0.0
            }
        })
    } else {
        0.0
    };
    apply_camera_input(view, rect, drag, operation, scroll_y);
}
