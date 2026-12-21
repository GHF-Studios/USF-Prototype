//! Camera-only pointer navigation shared by runtime workbench canvases.
use crate::viewport::{screen_delta_to_world, ViewMode, ViewState};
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

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn rect() -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0))
    }

    #[test]
    fn orthographic_pan_and_zoom_change_camera_without_touching_instances() {
        let mut view = ViewState::default();
        view.mode = ViewMode::Xz;
        let mut single_motion = view.clone();
        let instances = view.instances.clone();
        let original_center = view.center;
        let original_range = view.range;

        for frame_delta in [Vec2::new(45.0, -20.0), Vec2::new(75.0, -40.0)] {
            apply_camera_input(&mut view, rect(), frame_delta, CameraDrag::Pan, 0.0);
        }
        apply_camera_input(&mut view, rect(), Vec2::ZERO, CameraDrag::Pan, 80.0);
        apply_camera_input(
            &mut single_motion,
            rect(),
            Vec2::new(120.0, -60.0),
            CameraDrag::Pan,
            80.0,
        );

        assert_ne!(view.center, original_center);
        assert!(view.range < original_range);
        assert_eq!(view.center, single_motion.center);
        assert_eq!(view.range, single_motion.range);
        assert_eq!(view.instances, instances);
    }

    #[test]
    fn perspective_orbit_and_pan_change_only_camera_state() {
        let mut view = ViewState::default();
        let instances = view.instances.clone();
        let original = (view.center, view.yaw, view.pitch, view.distance);

        apply_camera_input(
            &mut view,
            rect(),
            Vec2::new(35.0, -20.0),
            CameraDrag::Orbit,
            -50.0,
        );
        assert_ne!(view.yaw, original.1);
        assert_ne!(view.pitch, original.2);
        assert!(view.distance > original.3);

        let orbit_center = view.center;
        apply_camera_input(
            &mut view,
            rect(),
            Vec2::new(-45.0, 22.0),
            CameraDrag::Pan,
            0.0,
        );
        assert_ne!(view.center, orbit_center);
        assert_eq!(view.instances, instances);
    }
}
