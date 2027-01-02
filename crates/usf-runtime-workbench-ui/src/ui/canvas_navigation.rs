//! Camera navigation shared by runtime workbench canvases.
use crate::runtime::{ObservationContext, ScaleSelection, UniverseSnapshot};
use crate::ui::viewport::{
    camera_basis, keep_focus_on_heading, place_camera_on_boom, screen_delta_to_world,
    translate_camera_rig, ViewMode, ViewState,
};
use egui::{self, Context, Key, PointerButton, Rect, Response, Ui, Vec2};
use usf_core::Scale;

const ORBIT_RADIANS_PER_PIXEL: f64 = 0.01;
const FLY_LOOK_RADIANS_PER_PIXEL: f64 = 0.003;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraDrag {
    Pan,
    Orbit,
}

/// Apply pointer navigation to the viewport camera only. Data providers,
/// observation locations, and representation settings are not inputs here.
pub fn apply_camera_input(view: &mut ViewState, rect: Rect, drag: Vec2, operation: CameraDrag) {
    if drag.x.is_finite() && drag.y.is_finite() {
        if operation == CameraDrag::Orbit && view.mode == ViewMode::Perspective {
            view.yaw -= drag.x as f64 * ORBIT_RADIANS_PER_PIXEL;
            view.pitch = (view.pitch + drag.y as f64 * ORBIT_RADIANS_PER_PIXEL).clamp(-1.5, 1.5);
            place_camera_on_boom(view);
        } else {
            let world_delta = screen_delta_to_world(drag, view, rect);
            translate_camera_rig(view, world_delta.map(|delta| -delta));
        }
    }
}

/// Bind the same pointer gestures in every projection. Wheel scale zoom is
/// handled separately from the explicit base boom control.
pub fn handle_canvas(ui: &Ui, response: &Response, rect: Rect, view: &mut ViewState) {
    handle_cursor_navigation(ui, response, view);
    if view.cursor_locked {
        return;
    }
    response.clone().on_hover_text(
        "Left drag orbits · right/middle drag pans · wheel zooms across scales · Z flies (2D switches to 3D)",
    );
    let (drag, operation) = if response.dragged_by(PointerButton::Middle)
        || response.dragged_by(PointerButton::Secondary)
    {
        (response.drag_delta(), CameraDrag::Pan)
    } else if response.dragged_by(PointerButton::Primary) {
        (response.drag_delta(), CameraDrag::Orbit)
    } else {
        (Vec2::ZERO, CameraDrag::Pan)
    };
    if drag != Vec2::ZERO && view.mode != ViewMode::Perspective {
        enter_perspective(view);
    }
    apply_camera_input(view, rect, drag, operation);
}

/// Apply continuous local zoom, wrapping to the neighboring scale at either
/// end of the local zoom band while preserving apparent camera distance.
pub fn handle_global_scale_wheel(
    ui: &Ui,
    response: &Response,
    view: &mut ViewState,
    observation: &mut ObservationContext,
    snapshot: &UniverseSnapshot,
) {
    if !response.hovered() || view.cursor_locked {
        return;
    }
    let scroll_y = wheel_zoom_delta(ui);
    if !scroll_y.is_finite() || scroll_y == 0.0 {
        return;
    }
    let line_speed = ui
        .ctx()
        .options(|options| options.input_options.line_scroll_speed)
        .max(1.0);
    let bounded_scroll = scroll_y.clamp(-line_speed * 8.0, line_speed * 8.0);
    let zoom_delta = f64::from(bounded_scroll / line_speed) * 0.1;
    #[cfg(feature = "profiling-tracy")]
    let initial_scale = view.focus_address.scale().exponent();
    #[cfg(feature = "profiling-tracy")]
    let initial_zoom = view.scale_zoom_log10;
    #[cfg(feature = "profiling-tracy")]
    let _span = bevy::log::info_span!(
        "usf.camera.scale_wheel",
        from_scale = initial_scale,
        scroll = bounded_scroll,
        from_local_zoom = initial_zoom,
        zoom_delta,
    )
    .entered();
    let next_zoom = view.scale_zoom_log10 + zoom_delta;
    view.scale_zoom_log10 = next_zoom;
    for _ in 0..8 {
        let direction = if view.scale_zoom_log10 > 0.5 {
            -1
        } else if view.scale_zoom_log10 < -0.5 {
            1
        } else {
            break;
        };
        let current_scale = view.focus_address.scale();
        let Some(next_scale) = Scale::new(current_scale.exponent() + direction) else {
            view.scale_zoom_log10 = view.scale_zoom_log10.clamp(-0.5, 0.5);
            break;
        };
        #[cfg(feature = "profiling-tracy")]
        let _rebase_span = bevy::log::info_span!(
            "usf.camera.scale_rebase",
            from_scale = current_scale.exponent(),
            to_scale = next_scale.exponent(),
            local_zoom = view.scale_zoom_log10,
        )
        .entered();
        let next_label = next_scale.exponent().to_string();
        if !snapshot.scales.iter().any(|scale| scale == &next_label)
            || !view.rebase_scale(current_scale, next_scale)
        {
            view.scale_zoom_log10 = view.scale_zoom_log10.clamp(-0.5, 0.5);
            break;
        }
        view.scale_zoom_log10 += if direction < 0 { -1.0 } else { 1.0 };
        observation.scale = ScaleSelection::Specific(next_label);
    }
    match view.mode {
        ViewMode::Perspective => place_camera_on_boom(view),
        ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => view.position = view.focus_point,
    }
}

/// Sum only wheel events delivered in this frame, in egui point units. The
/// smoothed scroll value lingers and would replay a single wheel gesture.
pub(crate) fn wheel_zoom_delta(ui: &Ui) -> f32 {
    let line_speed = ui
        .ctx()
        .options(|options| options.input_options.line_scroll_speed);
    let page_height = ui.ctx().content_rect().height();
    ui.input(|input| {
        input
            .raw
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::MouseWheel { unit, delta, .. } => Some(match unit {
                    egui::MouseWheelUnit::Point => delta.y,
                    egui::MouseWheelUnit::Line => delta.y * line_speed,
                    egui::MouseWheelUnit::Page => delta.y * page_height,
                }),
                _ => None,
            })
            .sum()
    })
}

/// Z over a viewport toggles native cursor lock and fly navigation. Escape or
/// losing window focus releases the cursor so it cannot remain trapped.
pub fn handle_cursor_navigation(ui: &Ui, response: &Response, view: &mut ViewState) {
    let (toggle, escape, focused, mouse_delta, keys, dt) = ui.input(|input| {
        let mouse_delta = input.raw.events.iter().fold(Vec2::ZERO, |sum, event| {
            if let egui::Event::MouseMoved(delta) = event {
                sum + *delta
            } else {
                sum
            }
        });
        (
            (view.cursor_locked || response.hovered()) && input.key_pressed(Key::Z),
            input.key_pressed(Key::Escape),
            input.viewport().focused,
            mouse_delta,
            [
                input.key_down(Key::W),
                input.key_down(Key::S),
                input.key_down(Key::A),
                input.key_down(Key::D),
                input.modifiers.ctrl,
                input.key_down(Key::Space),
            ],
            input.stable_dt.min(0.05) as f64,
        )
    });

    if view.cursor_locked && (escape || focused == Some(false)) {
        release_cursor(ui.ctx(), view);
    } else if toggle {
        if view.mode != ViewMode::Perspective {
            enter_perspective(view);
        }
        set_cursor_locked(ui.ctx(), view, !view.cursor_locked);
    }
    if !view.cursor_locked {
        return;
    }
    // Keep egui's per-frame cursor output hidden as well as sending the native
    // visibility command. egui-winit reveals the native cursor when applying a
    // non-None icon, so a later icon change can undo a one-shot hide command.
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);

    if mouse_delta != Vec2::ZERO {
        view.yaw -= mouse_delta.x as f64 * FLY_LOOK_RADIANS_PER_PIXEL;
        view.pitch =
            (view.pitch + mouse_delta.y as f64 * FLY_LOOK_RADIANS_PER_PIXEL).clamp(-1.5, 1.5);
        keep_focus_on_heading(view);
    }

    let (right, _, forward) = camera_basis(view);
    let mut movement = [0.0; 3];
    for axis in 0..3 {
        movement[axis] += (keys[0] as i8 - keys[1] as i8) as f64 * forward[axis];
        movement[axis] += (keys[3] as i8 - keys[2] as i8) as f64 * right[axis];
    }
    movement[2] += keys[5] as i8 as f64 - keys[4] as i8 as f64;
    let length = movement
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    if length > 0.0 && dt > 0.0 {
        let speed = view.movement_speed.abs().clamp(0.1, 100.0);
        let delta = movement.map(|direction| direction / length * speed * dt);
        translate_camera_rig(view, delta);
    }
    // winit does not implement Locked on X11. Confine to the native window and
    // warp back into this canvas after reading raw motion to keep the hidden
    // pointer from crossing into the workbench panels.
    if uses_x11_cursor_confinement() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::CursorPosition(
                response.rect.center(),
            ));
    }
    ui.ctx().request_repaint();
}

/// Turn a plane projection into the shared perspective camera while keeping
/// the camera at the same world position and looking along its current heading.
pub(crate) fn enter_perspective(view: &mut ViewState) {
    if view.mode == ViewMode::Perspective {
        return;
    }
    view.mode = ViewMode::Perspective;
    keep_focus_on_heading(view);
}

pub fn release_cursor(context: &Context, view: &mut ViewState) {
    if view.cursor_locked {
        set_cursor_locked(context, view, false);
    }
}

fn set_cursor_locked(context: &Context, view: &mut ViewState, locked: bool) {
    view.cursor_locked = locked;
    context.send_viewport_cmd(egui::ViewportCommand::CursorGrab(if locked {
        if uses_x11_cursor_confinement() {
            egui::viewport::CursorGrab::Confined
        } else {
            egui::viewport::CursorGrab::Locked
        }
    } else {
        egui::viewport::CursorGrab::None
    }));
    context.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!locked));
}

fn uses_x11_cursor_confinement() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("WINIT_UNIX_BACKEND").is_some_and(|backend| backend == "x11")
            || (std::env::var_os("WINIT_UNIX_BACKEND").is_none()
                && std::env::var_os("WAYLAND_DISPLAY").is_none())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}
