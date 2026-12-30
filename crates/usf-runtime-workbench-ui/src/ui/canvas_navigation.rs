//! Camera-only pointer navigation shared by runtime workbench canvases.
use crate::runtime::UniverseSnapshot;
use crate::ui::viewport::{
    ViewMode, ViewState, camera_basis, keep_focus_on_heading, place_camera_on_boom,
    screen_delta_to_world, translate_camera_rig,
};
use eframe::egui::{self, Context, Key, PointerButton, Rect, Response, Ui, Vec2};

const ORBIT_RADIANS_PER_PIXEL: f64 = 0.01;
const ZOOM_PER_SCROLL_POINT: f64 = 0.0015;
const MIN_ZOOM: f64 = 0.01;
const MAX_ZOOM: f64 = 1.0e6;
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

/// Bind the same gestures in every projection: left-drag orbits, secondary or
/// middle-drag pans, and wheel zooms. Navigating from a plane first enters 3D.
pub fn handle_canvas(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
) {
    handle_cursor_navigation(ui, response, view);
    if view.cursor_locked {
        return;
    }
    response.clone().on_hover_text(
        "Left drag orbits · right/middle drag pans · wheel zooms and reveals scale detail · Z flies (2D switches to 3D)",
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
    handle_wheel_zoom(ui, response, view, snapshot);
}

/// Apply camera zoom to every viewport and semantic scale steps while viewing
/// a composite, including canvases owned by selection or translation tools.
pub fn handle_wheel_zoom(
    ui: &Ui,
    response: &Response,
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
) {
    if !response.hovered() || view.cursor_locked {
        return;
    }
    let scroll_y = ui.input(|input| input.smooth_scroll_delta.y);
    if !scroll_y.is_finite() {
        return;
    }
    let aspect = response.rect.width() / response.rect.height().max(1.0);
    advance_composite_detail(view, snapshot, f64::from(scroll_y), aspect);
    if scroll_y == 0.0 {
        return;
    }
    let factor = (-f64::from(scroll_y) * ZOOM_PER_SCROLL_POINT)
        .exp()
        .clamp(0.5, 2.0);
    match view.mode {
        ViewMode::Perspective => {
            view.boom_length = (view.boom_length * factor).clamp(MIN_ZOOM, MAX_ZOOM);
            place_camera_on_boom(view);
        }
        ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => {
            view.range = (view.range * factor).clamp(MIN_ZOOM, MAX_ZOOM)
        }
    }
}

fn advance_composite_detail(
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
    scroll: f64,
    aspect: f32,
) {
    const SCALE_SCROLL_STEP: f64 = 80.0;
    if !view.observed_scale.is_all() || snapshot.scales.is_empty() {
        view.composite_scale_scroll = 0.0;
        return;
    }

    if view.chart_anchor.is_none() {
        if let Some(scale) = view
            .composite_scale_floor
            .as_deref()
            .or_else(|| snapshot.scales.last().map(String::as_str))
        {
            view.chart_anchor =
                crate::ui::scale_navigation::anchor_for_scale(view, snapshot, scale);
        }
    }
    view.composite_scale_scroll += scroll;
    while view.composite_scale_scroll.abs() >= SCALE_SCROLL_STEP {
        let toward_finer = view.composite_scale_scroll > 0.0;
        let Some(active_scale) =
            crate::ui::scale_navigation::step(view, snapshot, toward_finer, aspect)
        else {
            // A prior step can change the anchor before the POC has serviced
            // that chart's next aperture. Preserve remaining wheel movement;
            // the next frame retries it against the newly observed mapping.
            if !waiting_for_composite_mapping(view, snapshot, toward_finer) {
                view.composite_scale_scroll = 0.0;
            }
            break;
        };
        view.composite_scale_floor = Some(active_scale);
        view.composite_scale_scroll += if toward_finer {
            -SCALE_SCROLL_STEP
        } else {
            SCALE_SCROLL_STEP
        };
    }
}

fn waiting_for_composite_mapping(
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    toward_finer: bool,
) -> bool {
    let Some(anchor) = view.chart_anchor else {
        return false;
    };
    let Some(current) = crate::ui::scale_navigation::chart_scale(snapshot, anchor)
        .and_then(|scale| crate::ui::scale_navigation::parse_scale_label(&scale))
    else {
        return false;
    };
    let has_next_scale = snapshot.scales.iter().any(|scale| {
        crate::ui::scale_navigation::parse_scale_label(scale).is_some_and(|scale| {
            if toward_finer {
                scale < current
            } else {
                scale > current
            }
        })
    });
    has_next_scale
        && !snapshot.spatial_chart_mappings.iter().any(|mapping| {
            mapping.target == anchor
                && crate::ui::scale_navigation::chart_scale(snapshot, mapping.source)
                    .and_then(|scale| crate::ui::scale_navigation::parse_scale_label(&scale))
                    .is_some_and(|scale| {
                        if toward_finer {
                            scale < current
                        } else {
                            scale > current
                        }
                    })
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
