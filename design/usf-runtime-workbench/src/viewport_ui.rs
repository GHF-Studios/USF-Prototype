use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, Vec2};
use usf::{
    phenomenon::PhenomenonId,
    runtime::{InspectableValue, ObservationContext, RuntimeCommand, UniverseSnapshot},
};

use crate::viewport::{project_world, screen_delta_to_world, ViewMode, ViewState};

const MASS_RADIUS: f32 = 8.0;
const GIZMO_WORLD_LENGTH: f64 = 1.4;
const GIZMO_HIT_RADIUS: f32 = 9.0;
const MIN_GIZMO_PIXELS: f32 = 10.0;

use crate::visualization::{
    providers::{provide, ProviderId, ProviderRequest},
    representations::{canvas, controls},
    Dataset, SourceIdentity,
};

#[derive(Clone, Debug)]
struct PointView {
    id: PhenomenonId,
    position: [f64; 3],
    source: SourceIdentity,
    radius_pixels: f32,
}

#[derive(Clone, Debug)]
struct TranslationDrag {
    id: PhenomenonId,
    axis: usize,
    origin: [f64; 3],
    start_pointer: Pos2,
    field_value: InspectableValue,
    field_id: String,
    address: String,
    was_running: bool,
}

#[derive(Clone, Debug)]
enum ActiveGesture {
    Translate(TranslationDrag),
    Pan {
        start_pointer: Pos2,
        initial_center: [f64; 3],
        button: egui::PointerButton,
    },
    Orbit {
        start_pointer: Pos2,
        yaw: f64,
        pitch: f64,
    },
}

#[derive(Default)]
pub struct ViewportUiState {
    active: Option<ActiveGesture>,
}

impl ViewportUiState {
    pub fn is_translating(&self) -> bool {
        matches!(self.active.as_ref(), Some(ActiveGesture::Translate(_)))
    }
}

pub struct PendingEdit {
    pub command: RuntimeCommand,
    pub resume_after_success: bool,
}

/// The render result keeps allocation, targets, and visible diagnostics observable to callers.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Render diagnostics are consumed by the startup layout regressions"
    )
)]
pub struct ViewportOutput {
    pub pending_edit: Option<PendingEdit>,
    pub canvas_rect: Rect,
    pub point_target_count: usize,
    pub errors: Vec<String>,
    pub empty_state: Option<String>,
}

pub fn draw(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    observation: &mut ObservationContext,
    snapshot: &UniverseSnapshot,
    interaction: &mut ViewportUiState,
    running: &mut bool,
) -> ViewportOutput {
    // Reserve the workspace before laying out local controls; the canvas uses the remainder.
    ui.set_min_size(ui.available_size());
    draw_toolbar(ui, view, snapshot, observation);
    ui.add_space(5.0);

    let available = ui.available_size().max(Vec2::splat(1.0));
    let (response, painter) =
        ui.allocate_painter(available, Sense::click_and_drag().union(Sense::drag()));
    let rect = response.rect;
    painter.rect_filled(rect, 5.0, Color32::from_rgb(19, 25, 34));
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, Color32::from_rgb(60, 72, 88)),
        egui::StrokeKind::Inside,
    );

    let canvas = canvas::draw_instances(&painter, rect, view, snapshot, observation);
    let points: Vec<PointView> = canvas
        .points
        .into_iter()
        .filter_map(|item| {
            Some(PointView {
                id: item.point.phenomenon_id?,
                position: item.point.position,
                source: item.point.source,
                radius_pixels: item.radius_pixels,
            })
        })
        .collect();

    let empty_state = if canvas.errors.is_empty() {
        if !view.instances.iter().any(|instance| instance.visible) {
            Some("No visible layers. Enable a layer in Layers.".to_owned())
        } else if points.is_empty()
            && view
                .instances
                .iter()
                .any(|instance| instance.visible && instance.provider.id == ProviderId::PointMasses)
        {
            Some("No masses to display for this observation.".to_owned())
        } else {
            None
        }
    } else {
        None
    };

    let pending_edit = handle_input(
        ui,
        response,
        rect,
        view,
        observation,
        snapshot,
        interaction,
        running,
        &points,
    );

    if let Some(ActiveGesture::Translate(drag)) = interaction.active.as_ref() {
        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
            let delta = axis_world_delta(
                drag.start_pointer,
                pointer,
                drag.origin,
                drag.axis,
                view,
                rect,
            );
            let candidate = std::array::from_fn(|axis| drag.origin[axis] + delta[axis]);
            if let Some(candidate_screen) = project_world(candidate, view, rect) {
                painter.line_segment(
                    [
                        project_world(drag.origin, view, rect).unwrap_or(candidate_screen),
                        candidate_screen,
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(250, 200, 93, 150)),
                );
                painter.circle_filled(
                    candidate_screen,
                    MASS_RADIUS,
                    Color32::from_rgba_unmultiplied(250, 200, 93, 140),
                );
            }
        }
    }

    if let Some(selected) = observation.selected_phenomenon {
        if let Some(point) = points.iter().find(|point| point.id == selected) {
            draw_gizmo(&painter, rect, view, point.position);
        }
    }

    let missing = snapshot
        .computed_field_samples
        .iter()
        .filter(|sample| sample.result.is_err())
        .count();
    painter.text(
        rect.left_top() + Vec2::new(12.0, 10.0),
        egui::Align2::LEFT_TOP,
        format!(
            "{} · {} probes",
            mode_label(view.mode),
            observation.field_probes.len()
        ),
        egui::FontId::proportional(12.0),
        Color32::from_rgb(191, 204, 218),
    );
    draw_map_status(&painter, rect, view, snapshot, observation);
    if !canvas.errors.is_empty() {
        let text = painter.layout(
            canvas.errors.join(" · "),
            egui::FontId::proportional(12.0),
            Color32::LIGHT_RED,
            (rect.width() - 24.0).max(1.0),
        );
        painter.galley(
            rect.left_top() + Vec2::new(12.0, 66.0),
            text,
            Color32::LIGHT_RED,
        );
    }
    if let Some(message) = &empty_state {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            message,
            egui::FontId::proportional(14.0),
            Color32::from_rgb(191, 204, 218),
        );
    }
    if missing > 0 {
        painter.text(
            rect.right_top() + Vec2::new(-12.0, 10.0),
            egui::Align2::RIGHT_TOP,
            format!("{missing} sample errors · see inspector"),
            egui::FontId::proportional(12.0),
            Color32::from_rgb(250, 150, 130),
        );
    }
    ViewportOutput {
        pending_edit,
        canvas_rect: rect,
        point_target_count: points.len(),
        errors: canvas.errors,
        empty_state,
    }
}

fn draw_map_status(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    let Ok(data) = provide(
        snapshot,
        observation,
        &ProviderRequest::new(ProviderId::OrbitalSemantics),
    ) else {
        return;
    };
    let Dataset::OrbitalSemantics(orbit) = data.data else {
        return;
    };
    if orbit.classification == "elliptic-binary" {
        if let Some(position) = project_world(orbit.barycenter, view, rect) {
            let color = Color32::from_rgb(255, 230, 125);
            painter.circle_stroke(position, 8.0, Stroke::new(1.7, color));
            for delta in [Vec2::new(11.0, 0.0), Vec2::new(0.0, 11.0)] {
                painter.line_segment(
                    [position - delta, position + delta],
                    Stroke::new(1.4, color),
                );
            }
            painter.text(
                position + Vec2::new(12.0, -9.0),
                egui::Align2::LEFT_CENTER,
                "Barycenter",
                egui::FontId::proportional(11.0),
                color,
            );
        }
    }
    painter.text(
        rect.left_top() + Vec2::new(12.0, 29.0),
        egui::Align2::LEFT_TOP,
        format!(
            "{} · {} · Δ influence {:.3} · t = {:.3}",
            orbit.active_model,
            orbit.classification,
            orbit.perturbation_ratio,
            orbit.simulation_time
        ),
        egui::FontId::proportional(12.0),
        Color32::from_rgb(225, 233, 241),
    );
    let positions = provide(
        snapshot,
        observation,
        &ProviderRequest::new(ProviderId::PointMasses),
    );
    let velocities = provide(
        snapshot,
        observation,
        &ProviderRequest::new(ProviderId::Velocities),
    );
    if let (Ok(positions), Ok(velocities)) = (positions, velocities) {
        if let (Dataset::WorldPoints(points), Dataset::WorldVectors(velocities)) =
            (positions.data, velocities.data)
        {
            if points.len() == 2 && orbit.classification == "elliptic-binary" {
                let first = observation
                    .selected_phenomenon
                    .and_then(|id| points.iter().find(|point| point.phenomenon_id == Some(id)))
                    .unwrap_or(&points[0]);
                let second = points
                    .iter()
                    .find(|point| point.phenomenon_id != first.phenomenon_id)
                    .unwrap_or(&points[1]);
                let velocity = |id| {
                    velocities
                        .iter()
                        .find(|sample| sample.phenomenon_id == id)
                        .and_then(|sample| sample.value.as_ref().ok())
                        .copied()
                };
                if let (Some(first_velocity), Some(second_velocity)) = (
                    velocity(first.phenomenon_id),
                    velocity(second.phenomenon_id),
                ) {
                    let position: [f64; 3] =
                        std::array::from_fn(|axis| second.position[axis] - first.position[axis]);
                    let velocity: [f64; 3] =
                        std::array::from_fn(|axis| second_velocity[axis] - first_velocity[axis]);
                    painter.text(
                        rect.left_top() + Vec2::new(12.0, 47.0),
                        egui::Align2::LEFT_TOP,
                        format!(
                            "Relative state · Δr ({:.3}, {:.3}, {:.3}) · Δv ({:.3}, {:.3}, {:.3})",
                            position[0],
                            position[1],
                            position[2],
                            velocity[0],
                            velocity[1],
                            velocity[2]
                        ),
                        egui::FontId::proportional(11.0),
                        Color32::from_rgb(195, 207, 220),
                    );
                }
            }
        }
    }
    painter.text(
        rect.left_bottom() + Vec2::new(12.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        "Recent history  —  Short prediction  ···  One-period geometry  ━",
        egui::FontId::proportional(11.0),
        Color32::from_rgb(211, 218, 227),
    );
}

fn draw_toolbar(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("View");
        for (mode, label) in [
            (ViewMode::Xy, "XY"),
            (ViewMode::Xz, "XZ"),
            (ViewMode::Yz, "YZ"),
            (ViewMode::Perspective, "3D"),
        ] {
            if ui.selectable_label(view.mode == mode, label).clicked() {
                view.mode = mode;
            }
        }
    });
    controls::draw_layers_menu(ui, &mut view.instances, snapshot, observation);
}

fn draw_gizmo(painter: &egui::Painter, rect: Rect, view: &ViewState, origin: [f64; 3]) {
    for axis in visible_axes(view.mode) {
        let (start, end, enabled) = axis_projection(origin, axis, view, rect);
        let color = axis_color(axis, if enabled { 1.0 } else { 0.35 });
        painter.arrow(start, end - start, Stroke::new(2.5, color));
    }
}

fn handle_input(
    ui: &mut egui::Ui,
    response: Response,
    rect: Rect,
    view: &mut ViewState,
    observation: &mut ObservationContext,
    snapshot: &UniverseSnapshot,
    interaction: &mut ViewportUiState,
    running: &mut bool,
    points: &[PointView],
) -> Option<PendingEdit> {
    let mut pending_edit = None;
    let pointer = ui.input(|input| input.pointer.interact_pos());
    if response.clicked() {
        if let Some(pointer) = pointer {
            observation.selected_phenomenon =
                hit_point(pointer, points, view, rect).map(|mass| mass.id);
        }
    }

    if response.drag_started_by(egui::PointerButton::Primary) {
        if let Some(pointer) = pointer {
            let selected_mass = observation
                .selected_phenomenon
                .and_then(|id| points.iter().find(|mass| mass.id == id));
            if let Some(mass) = selected_mass {
                if let Some(axis) = hit_gizmo(pointer, mass.position, view, rect) {
                    if let SourceIdentity::StoredField { field_id, address } = &mass.source {
                        if field_id == "point-masses" {
                            if let Some(field_value) = field_value(snapshot, field_id, address) {
                                interaction.active =
                                    Some(ActiveGesture::Translate(TranslationDrag {
                                        id: mass.id,
                                        axis,
                                        origin: mass.position,
                                        start_pointer: pointer,
                                        field_value,
                                        field_id: field_id.clone(),
                                        address: address.clone(),
                                        was_running: *running,
                                    }));
                                *running = false;
                            }
                        }
                    }
                }
            }
            if interaction.active.is_none() {
                interaction.active = Some(match view.mode {
                    ViewMode::Perspective => ActiveGesture::Orbit {
                        start_pointer: pointer,
                        yaw: view.yaw,
                        pitch: view.pitch,
                    },
                    _ => ActiveGesture::Pan {
                        start_pointer: pointer,
                        initial_center: view.center,
                        button: egui::PointerButton::Primary,
                    },
                });
            }
        }
    }

    if response.drag_started_by(egui::PointerButton::Secondary) {
        if let Some(start_pointer) = pointer {
            interaction.active = Some(ActiveGesture::Pan {
                start_pointer,
                initial_center: view.center,
                button: egui::PointerButton::Secondary,
            });
        }
    }

    if let Some(active) = interaction.active.clone() {
        let pointer_now = pointer.or_else(|| ui.input(|input| input.pointer.latest_pos()));
        match active {
            ActiveGesture::Translate(drag) => {
                let (cancelled, primary_down) = ui.input(|input| {
                    (
                        input.key_pressed(egui::Key::Escape),
                        input.pointer.button_down(egui::PointerButton::Primary),
                    )
                });
                let released = response.drag_stopped_by(egui::PointerButton::Primary);
                let lost_capture = !primary_down && !released;
                if released || cancelled || lost_capture {
                    let mut edit_queued = false;
                    if released && !cancelled && !lost_capture {
                        if let Some(pointer_now) = pointer_now {
                            let delta = axis_world_delta(
                                drag.start_pointer,
                                pointer_now,
                                drag.origin,
                                drag.axis,
                                view,
                                rect,
                            );
                            let candidate =
                                std::array::from_fn(|axis| drag.origin[axis] + delta[axis]);
                            if let Some(value) =
                                replace_mass_position(drag.field_value, drag.id, candidate)
                            {
                                edit_queued = true;
                                pending_edit = Some(PendingEdit {
                                    command: RuntimeCommand::SetFieldValue {
                                        field_id: drag.field_id,
                                        address: drag.address,
                                        value,
                                    },
                                    resume_after_success: drag.was_running,
                                });
                            }
                        }
                    }
                    if drag.was_running && !edit_queued {
                        *running = true;
                    }
                    interaction.active = None;
                }
            }
            ActiveGesture::Pan {
                start_pointer,
                initial_center,
                button,
            } => {
                let (cancelled, button_down) = ui.input(|input| {
                    (
                        input.key_pressed(egui::Key::Escape),
                        input.pointer.button_down(button),
                    )
                });
                let released = response.drag_stopped_by(button);
                if cancelled {
                    view.center = initial_center;
                    interaction.active = None;
                } else {
                    if button_down || released {
                        if let Some(pointer_now) = pointer_now {
                            let delta = pointer_now - start_pointer;
                            let world = screen_delta_to_world(delta, view, rect);
                            view.center =
                                std::array::from_fn(|axis| initial_center[axis] - world[axis]);
                        }
                    }
                    if released || !button_down {
                        interaction.active = None;
                    }
                }
            }
            ActiveGesture::Orbit {
                start_pointer,
                yaw,
                pitch,
            } => {
                let (cancelled, primary_down) = ui.input(|input| {
                    (
                        input.key_pressed(egui::Key::Escape),
                        input.pointer.button_down(egui::PointerButton::Primary),
                    )
                });
                let released = response.drag_stopped_by(egui::PointerButton::Primary);
                if cancelled {
                    view.yaw = yaw;
                    view.pitch = pitch;
                    interaction.active = None;
                } else {
                    if primary_down || released {
                        if let Some(pointer_now) = pointer_now {
                            let delta = pointer_now - start_pointer;
                            if view.mode == ViewMode::Perspective {
                                view.yaw = yaw - delta.x as f64 * 0.008;
                                view.pitch = (pitch + delta.y as f64 * 0.008).clamp(-1.5, 1.5);
                            } else {
                                let world = screen_delta_to_world(delta, view, rect);
                                view.center =
                                    std::array::from_fn(|axis| view.center[axis] - world[axis]);
                            }
                        }
                    }
                    if released || !primary_down {
                        interaction.active = None;
                    }
                }
            }
        }
    }

    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let factor = (-scroll as f64 * 0.0015).exp().clamp(0.5, 2.0);
            if view.mode == ViewMode::Perspective {
                view.distance = (view.distance * factor).clamp(0.1, 1.0e6);
            } else {
                view.range = (view.range * factor).clamp(0.01, 1.0e6);
            }
        }
    }
    pending_edit
}

fn field_value(
    snapshot: &UniverseSnapshot,
    field_id: &str,
    address: &str,
) -> Option<InspectableValue> {
    snapshot
        .fields
        .iter()
        .find(|field| field.id == field_id)?
        .entries
        .iter()
        .find(|entry| entry.address == address)
        .map(|entry| entry.value.clone())
}

fn replace_mass_position(
    mut field: InspectableValue,
    id: PhenomenonId,
    position: [f64; 3],
) -> Option<InspectableValue> {
    let InspectableValue::Sequence(items) = &mut field else {
        return None;
    };
    let item = items.iter_mut().find(|item| matches!(item, InspectableValue::Record { fields, .. } if fields.iter().any(|(name, value)| name == "phenomenon" && matches!(value, InspectableValue::PhenomenonRef(found) if *found == id))))?;
    let InspectableValue::Record { fields, .. } = item else {
        return None;
    };
    let (_, value) = fields.iter_mut().find(|(name, _)| name == "position")?;
    *value = InspectableValue::Vector(position.to_vec());
    Some(field)
}

fn hit_point<'a>(
    pointer: Pos2,
    points: &'a [PointView],
    view: &ViewState,
    rect: Rect,
) -> Option<&'a PointView> {
    points
        .iter()
        .filter_map(|mass| {
            project_world(mass.position, view, rect).map(|position| (mass, position))
        })
        .filter(|(point, position)| position.distance(pointer) <= point.radius_pixels + 5.0)
        .min_by(|(_, a), (_, b)| a.distance(pointer).total_cmp(&b.distance(pointer)))
        .map(|(mass, _)| mass)
}

fn hit_gizmo(pointer: Pos2, origin: [f64; 3], view: &ViewState, rect: Rect) -> Option<usize> {
    visible_axes(view.mode)
        .into_iter()
        .filter_map(|axis| {
            let (start, end, enabled) = axis_projection(origin, axis, view, rect);
            if !enabled {
                return None;
            }
            (distance_to_segment(pointer, start, end) <= GIZMO_HIT_RADIUS).then_some(axis)
        })
        .min_by(|a, b| {
            let (a_start, a_end, _) = axis_projection(origin, *a, view, rect);
            let (b_start, b_end, _) = axis_projection(origin, *b, view, rect);
            distance_to_segment(pointer, a_start, a_end)
                .total_cmp(&distance_to_segment(pointer, b_start, b_end))
        })
}

fn axis_projection(
    origin: [f64; 3],
    axis: usize,
    view: &ViewState,
    rect: Rect,
) -> (Pos2, Pos2, bool) {
    let Some(start) = project_world(origin, view, rect) else {
        return (rect.center(), rect.center(), false);
    };
    let mut endpoint = origin;
    endpoint[axis] += GIZMO_WORLD_LENGTH;
    let Some(end) = project_world(endpoint, view, rect) else {
        return (start, start, false);
    };
    (start, end, start.distance(end) >= MIN_GIZMO_PIXELS)
}

fn axis_world_delta(
    start_pointer: Pos2,
    pointer: Pos2,
    origin: [f64; 3],
    axis: usize,
    view: &ViewState,
    rect: Rect,
) -> [f64; 3] {
    let (start, end, enabled) = axis_projection(origin, axis, view, rect);
    if !enabled {
        return [0.0; 3];
    }
    let projected_axis = end - start;
    let projected_world_unit = projected_axis / GIZMO_WORLD_LENGTH as f32;
    let denominator = projected_world_unit.length_sq();
    if denominator <= 1.0e-6 {
        return [0.0; 3];
    }
    let pixels = pointer - start_pointer;
    let amount = pixels.dot(projected_world_unit) / denominator;
    let mut delta = [0.0; 3];
    delta[axis] = amount as f64;
    delta
}

fn distance_to_segment(point: Pos2, start: Pos2, end: Pos2) -> f32 {
    let segment = end - start;
    let length_sq = segment.length_sq();
    if length_sq <= 1.0e-6 {
        return point.distance(start);
    }
    let t = ((point - start).dot(segment) / length_sq).clamp(0.0, 1.0);
    point.distance(start + segment * t)
}

fn visible_axes(mode: ViewMode) -> Vec<usize> {
    match mode {
        ViewMode::Xy => vec![0, 1],
        ViewMode::Xz => vec![0, 2],
        ViewMode::Yz => vec![1, 2],
        ViewMode::Perspective => vec![0, 1, 2],
    }
}

fn axis_color(axis: usize, alpha: f32) -> Color32 {
    match axis {
        0 => Color32::from_rgba_unmultiplied(242, 98, 91, (255.0 * alpha) as u8),
        1 => Color32::from_rgba_unmultiplied(108, 220, 148, (255.0 * alpha) as u8),
        _ => Color32::from_rgba_unmultiplied(102, 158, 255, (255.0 * alpha) as u8),
    }
}

fn mode_label(mode: ViewMode) -> &'static str {
    match mode {
        ViewMode::Xy => "XY",
        ViewMode::Xz => "XZ",
        ViewMode::Yz => "YZ",
        ViewMode::Perspective => "Perspective 3D",
    }
}

#[cfg(test)]
mod tests {
    use super::{axis_projection, axis_world_delta, draw, hit_gizmo, ViewportUiState};
    use crate::viewport::{ViewMode, ViewState};
    use eframe::egui::{pos2, vec2, CentralPanel, Context, Rect};
    use usf::runtime::{FieldProbe, ObservationContext, UniverseSnapshot};

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
    }

    #[test]
    fn gizmo_picking_and_translation_follow_only_the_selected_axis() {
        let mut view = ViewState::default();
        view.mode = ViewMode::Xy;
        let bounds = rect();
        let origin = [0.0, 0.0, 0.0];
        let (start, end, enabled) = axis_projection(origin, 0, &view, bounds);
        assert!(enabled);
        let pointer = start + (end - start) * 0.7;
        assert_eq!(hit_gizmo(pointer, origin, &view, bounds), Some(0));

        let delta = axis_world_delta(start, pointer, origin, 0, &view, bounds);
        assert!(delta[0] > 0.0);
        assert_eq!(delta[1], 0.0);
        assert_eq!(delta[2], 0.0);
    }

    #[test]
    fn perspective_gizmo_disables_an_axis_that_projects_edge_on() {
        let mut view = ViewState::default();
        view.mode = ViewMode::Perspective;
        view.yaw = 0.0;
        view.pitch = 0.0;
        let (_, _, x_enabled) = axis_projection([0.0; 3], 0, &view, rect());
        let (_, _, y_enabled) = axis_projection([0.0; 3], 1, &view, rect());
        assert!(!x_enabled);
        assert!(y_enabled);
    }

    #[test]
    fn viewport_camera_does_not_rewrite_observation_location_or_probe_samples() {
        let context = Context::default();
        let mut view = ViewState::default();
        view.center = [91.0, -44.0, 7.0];
        view.distance = 100.0;
        let mut observation = ObservationContext {
            location: vec![1.0, 2.0, 3.0],
            field_probes: vec![FieldProbe {
                id: 8,
                location: vec![4.0, 5.0, 6.0],
            }],
            ..ObservationContext::default()
        };
        let before = observation.clone();
        let snapshot = UniverseSnapshot {
            seed: 1,
            update_count: 0,
            status: String::new(),
            scales: Vec::new(),
            fields: Vec::new(),
            phenomena: Vec::new(),
            computed_field_samples: Vec::new(),
            trajectories: Vec::new(),
        };
        let mut interaction = ViewportUiState::default();
        let mut running = false;
        for size in [vec2(800.0, 600.0), vec2(420.0, 280.0)] {
            let raw_input = eframe::egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                ..Default::default()
            };
            view.center[0] += 19.0;
            view.distance *= 1.5;
            let mut output = context.run_ui(raw_input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let _ = draw(
                        ui,
                        &mut view,
                        &mut observation,
                        &snapshot,
                        &mut interaction,
                        &mut running,
                    );
                });
            });
            output.textures_delta.clear();
        }
        assert_eq!(observation, before);
    }
}
