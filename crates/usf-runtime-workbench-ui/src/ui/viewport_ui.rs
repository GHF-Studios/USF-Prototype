use crate::runtime::{
    InspectableValue, ObservationContext, RuntimeAccess, RuntimeCommand, ScaleSelection,
    SpatialGeometrySnapshot, UniverseSnapshot,
};
use eframe::egui::{self, Color32, Pos2, Rect, Response, Stroke, Vec2};
use usf_core::{
    Scale,
    phenomenon::{PhenomenonId, RealizationId},
};

use crate::ui::{
    canvas_navigation,
    viewport::{
        ViewMode, ViewState, place_camera_on_boom, project_world, screen_delta_to_world,
        translate_camera_rig,
    },
};

const POINT_RADIUS: f32 = 8.0;
const GIZMO_WORLD_LENGTH: f64 = 1.4;
const GIZMO_HIT_RADIUS: f32 = 9.0;
const MIN_GIZMO_PIXELS: f32 = 10.0;

fn scale_selection_matches(selection: &ScaleSelection, scale: &str) -> bool {
    selection
        .specific()
        .is_none_or(|selected| selected == scale)
}

use crate::ui::visualization::{SourceIdentity, providers::ProviderId, representations::canvas};

#[derive(Clone, Debug)]
struct PointView {
    id: PhenomenonId,
    realization_id: Option<RealizationId>,
    scale: String,
    position: [f64; 3],
    source: SourceIdentity,
    radius_pixels: f32,
}

#[derive(Clone, Debug)]
struct TranslationDrag {
    id: PhenomenonId,
    realization_id: Option<RealizationId>,
    scale: String,
    property_id: String,
    axis: usize,
    origin: [f64; 3],
    start_pointer: Pos2,
    was_running: bool,
}

#[derive(Clone, Debug)]
enum ActiveGesture {
    Translate(TranslationDrag),
    Pan {
        start_pointer: Pos2,
        initial_position: [f64; 3],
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

pub fn draw(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    observation: &mut ObservationContext,
    snapshot: &UniverseSnapshot,
    state: &dyn RuntimeAccess,
    interaction: &mut ViewportUiState,
    running: &mut bool,
    providers: &crate::ui::visualization::providers::ProviderRegistry,
) -> Option<PendingEdit> {
    observation.location = view.observation_origin().to_vec();
    // Reserve the workspace before laying out local controls; the canvas uses the remainder.
    ui.set_min_size(ui.available_size());
    ui.add_space(5.0);

    let frame =
        crate::ui::viewport_canvas::begin(ui, view, crate::ui::viewport_canvas::Interaction::Tools);
    let rect = frame.rect;
    view.update_tracking(snapshot, rect.width() / rect.height().max(1.0));
    let wheel_zoomed = frame.response.hovered()
        && !view.cursor_locked
        && ui.input(|input| input.smooth_scroll_delta.y != 0.0);
    rebase_scale_after_zoom(view, observation, snapshot, wheel_zoomed);
    let response = &frame.response;
    let painter = &frame.painter;
    observation.location = view.observation_origin().to_vec();

    let canvas =
        canvas::draw_composition(painter, rect, view, snapshot, observation, state, providers);
    let points: Vec<PointView> = canvas
        .points
        .into_iter()
        .filter_map(|item| {
            let id = item.point.phenomenon_id?;
            Some(PointView {
                id,
                realization_id: item.point.realization_id,
                scale: snapshot
                    .phenomena
                    .iter()
                    .find(|phenomenon| {
                        phenomenon.id == id
                            && phenomenon.properties.iter().any(|property| {
                                matches!(&property.value, InspectableValue::Vector(values)
                                    if values.as_slice() == item.point.position)
                            })
                    })
                    .map(|phenomenon| phenomenon.scale.clone())
                    .or_else(|| Some(item.point.scale.clone()))
                    .or_else(|| observation.scale.specific().map(str::to_owned))
                    .or_else(|| snapshot.selected_scale.clone())
                    .or_else(|| snapshot.scales.first().cloned())
                    .unwrap_or_default(),
                position: item.point.position,
                source: item.point.source,
                radius_pixels: item.radius_pixels,
            })
        })
        .collect();

    let empty_state = if canvas.errors.is_empty() {
        if !view.composition.layers.iter().any(|layer| layer.visible) {
            Some("Nothing is being visualized. Enable an item in Visualizations.".to_owned())
        } else if points.is_empty()
            && view
                .composition
                .layers
                .iter()
                .any(|layer| layer.visible && layer.source.id() == ProviderId::PhenomenonPoints)
        {
            Some("No Phenomena to display for this observation.".to_owned())
        } else {
            None
        }
    } else {
        None
    };

    let pending_edit = handle_input(
        ui,
        response.clone(),
        rect,
        view,
        observation,
        interaction,
        running,
        &points,
        if view
            .composition
            .layers
            .iter()
            .any(|layer| layer.visible && layer.source.id() == ProviderId::SpatialGeometry)
        {
            &snapshot.spatial_geometry
        } else {
            &[]
        },
        snapshot,
    );
    observation.location = view.observation_origin().to_vec();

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
                    POINT_RADIUS,
                    Color32::from_rgba_unmultiplied(250, 200, 93, 140),
                );
            }
        }
    }

    if let Some(selected) = observation.selected_phenomenon {
        if let Some(point) = points.iter().find(|point| {
            point.id == selected
                && scale_selection_matches(&observation.scale, &point.scale)
                && observation
                    .selected_realization
                    .is_none_or(|id| point.realization_id == Some(id))
        }) {
            draw_gizmo(&painter, rect, view, point.position);
        }
    }

    painter.text(
        rect.left_top() + Vec2::new(12.0, 10.0),
        egui::Align2::LEFT_TOP,
        format!(
            "{}{}",
            mode_label(view.mode),
            if view.cursor_locked {
                " · FLY: Z/Esc unlock · WASD · Space up · Ctrl down"
            } else {
                " · Z: fly"
            }
        ),
        egui::FontId::proportional(12.0),
        Color32::from_rgb(191, 204, 218),
    );
    draw_scale_context_hud(&painter, rect, snapshot, observation);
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
    crate::ui::viewport_canvas::finish(&frame, view);
    pending_edit
}

const SCALE_ZOOM_IN_BOUNDARY: f64 = 0.1;
const SCALE_ZOOM_OUT_BOUNDARY: f64 = 10.0;

/// Keep the camera inside one scale-local chart. Zoom crossing either bound
/// re-expresses its pose in the adjacent chart; the simulation clock is not
/// involved.
fn rebase_scale_after_zoom(
    view: &mut ViewState,
    observation: &mut ObservationContext,
    snapshot: &UniverseSnapshot,
    wheel_zoomed: bool,
) {
    if !wheel_zoomed
        || !observation.composite_scales
        || view.mode != crate::ui::viewport::ViewMode::Perspective
    {
        return;
    }
    let Some(current_label) = observation
        .scale
        .specific()
        .or(snapshot.selected_scale.as_deref())
    else {
        return;
    };
    let Ok(current_exponent) = current_label.parse::<i8>() else {
        return;
    };
    let next_exponent = if view.boom_length >= SCALE_ZOOM_OUT_BOUNDARY {
        current_exponent.checked_add(1)
    } else if view.boom_length <= SCALE_ZOOM_IN_BOUNDARY {
        current_exponent.checked_sub(1)
    } else {
        return;
    };
    let Some(next_exponent) = next_exponent else {
        return;
    };
    let Some(next_scale) = Scale::new(next_exponent) else {
        return;
    };
    let next_label = next_exponent.to_string();
    if !snapshot.scales.iter().any(|label| label == &next_label) {
        return;
    }
    let Some(current_scale) = Scale::new(current_exponent) else {
        return;
    };

    if !view.rebase_scale(current_scale, next_scale) {
        return;
    }
    let selection = ScaleSelection::Specific(next_label);
    view.observed_scale.clone_from(&selection);
    observation.scale = selection;
}

fn draw_scale_context_hud(
    painter: &egui::Painter,
    rect: Rect,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) {
    if observation.scale.is_all() {
        return;
    }
    let Some(scale) = snapshot
        .scale_contexts
        .iter()
        .find(|scale| observation.scale.specific() == Some(scale.scale.as_str()))
    else {
        return;
    };
    painter.text(
        rect.left_top() + Vec2::new(12.0, 28.0),
        egui::Align2::LEFT_TOP,
        format!(
            "S{} · 1 unit = {:.3e} {} · time {:.3}×",
            scale.scale,
            scale.canonical_length_per_local_unit,
            scale.canonical_spatial_unit,
            scale.local_time_rate / scale.clock_unit_scale,
        ),
        egui::FontId::proportional(11.0),
        Color32::from_rgb(154, 177, 198),
    );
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
    interaction: &mut ViewportUiState,
    running: &mut bool,
    points: &[PointView],
    geometry: &[SpatialGeometrySnapshot],
    snapshot: &UniverseSnapshot,
) -> Option<PendingEdit> {
    if view.cursor_locked {
        return None;
    }
    let mut pending_edit = None;
    let point_property = view
        .composition
        .layers
        .iter()
        .find(|layer| layer.visible && layer.source.id() == ProviderId::PhenomenonPoints)
        .and_then(|layer| layer.source.point_property().map(str::to_owned));
    let pointer = ui.input(|input| input.pointer.interact_pos());
    if response.clicked() {
        if let Some(pointer) = pointer {
            if let Some((id, realization_id, scale)) = hit_geometry(
                pointer,
                geometry,
                &observation.scale,
                observation.composite_scales,
                snapshot,
                view,
                rect,
            ) {
                observation.selected_phenomenon = Some(id);
                observation.selected_realization = realization_id;
                observation.scale = ScaleSelection::Specific(scale);
            } else {
                if let Some(point) = hit_point(pointer, points, view, rect) {
                    observation.selected_phenomenon = Some(point.id);
                    observation.selected_realization = point.realization_id;
                    observation.scale = ScaleSelection::Specific(point.scale.clone());
                } else {
                    observation.selected_phenomenon = None;
                    observation.selected_realization = None;
                }
            }
        }
    }

    if response.drag_started_by(egui::PointerButton::Primary) {
        if let Some(pointer) = pointer {
            let selected_mass = observation.selected_phenomenon.and_then(|id| {
                points.iter().find(|mass| {
                    mass.id == id
                        && scale_selection_matches(&observation.scale, &mass.scale)
                        && observation
                            .selected_realization
                            .is_none_or(|realization| mass.realization_id == Some(realization))
                })
            });
            if let Some(mass) = selected_mass {
                if let Some(axis) = hit_gizmo(pointer, mass.position, view, rect) {
                    if matches!(&mass.source, SourceIdentity::PhenomenonProperty { phenomenon_id, property_id }
                        if *phenomenon_id == mass.id && Some(property_id) == point_property.as_ref())
                    {
                        interaction.active = Some(ActiveGesture::Translate(TranslationDrag {
                            id: mass.id,
                            realization_id: mass.realization_id,
                            scale: mass.scale.clone(),
                            property_id: point_property
                                .clone()
                                .expect("a matching point source has a configured property"),
                            axis,
                            origin: mass.position,
                            start_pointer: pointer,
                            was_running: *running,
                        }));
                        *running = false;
                    }
                }
            }
            if interaction.active.is_none() {
                canvas_navigation::enter_perspective(view);
                interaction.active = Some(ActiveGesture::Orbit {
                    start_pointer: pointer,
                    yaw: view.yaw,
                    pitch: view.pitch,
                });
            }
        }
    }

    if response.drag_started_by(egui::PointerButton::Secondary) {
        if let Some(start_pointer) = pointer {
            canvas_navigation::enter_perspective(view);
            interaction.active = Some(ActiveGesture::Pan {
                start_pointer,
                initial_position: view.position,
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
                            let candidate: [f64; 3] =
                                std::array::from_fn(|axis| drag.origin[axis] + delta[axis]);
                            edit_queued = true;
                            pending_edit = Some(PendingEdit {
                                command: RuntimeCommand::SetPhenomenonProperty {
                                    phenomenon_id: drag.id,
                                    realization_id: drag.realization_id,
                                    scale: drag.scale.clone(),
                                    property_id: drag.property_id,
                                    value: InspectableValue::Vector(candidate.to_vec()),
                                },
                                resume_after_success: drag.was_running,
                            });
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
                initial_position,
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
                    let delta =
                        std::array::from_fn(|axis| initial_position[axis] - view.position[axis]);
                    translate_camera_rig(view, delta);
                    interaction.active = None;
                } else {
                    if button_down || released {
                        if let Some(pointer_now) = pointer_now {
                            let delta = pointer_now - start_pointer;
                            let world = screen_delta_to_world(delta, view, rect);
                            let position: [f64; 3] =
                                std::array::from_fn(|axis| initial_position[axis] - world[axis]);
                            let delta =
                                std::array::from_fn(|axis| position[axis] - view.position[axis]);
                            translate_camera_rig(view, delta);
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
                    place_camera_on_boom(view);
                    interaction.active = None;
                } else {
                    if primary_down || released {
                        if let Some(pointer_now) = pointer_now {
                            let delta = pointer_now - start_pointer;
                            if view.mode == ViewMode::Perspective {
                                view.yaw = yaw - delta.x as f64 * 0.008;
                                view.pitch = (pitch + delta.y as f64 * 0.008).clamp(-1.5, 1.5);
                                place_camera_on_boom(view);
                            } else {
                                let world = screen_delta_to_world(delta, view, rect);
                                translate_camera_rig(view, world.map(|value| -value));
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

    pending_edit
}

fn hit_geometry(
    pointer: Pos2,
    geometry: &[SpatialGeometrySnapshot],
    scale_selection: &ScaleSelection,
    composite_scales: bool,
    snapshot: &UniverseSnapshot,
    view: &ViewState,
    rect: Rect,
) -> Option<(PhenomenonId, Option<RealizationId>, String)> {
    geometry
        .iter()
        .filter(|mesh| {
            composite_scales
                || scale_selection
                    .specific()
                    .is_none_or(|scale| mesh.scale == scale)
        })
        .filter(|mesh| {
            mesh.triangles.iter().any(|triangle| {
                let Some(points) = triangle
                    .iter()
                    .map(|&index| mesh.vertices.get(index as usize))
                    .collect::<Option<Vec<_>>>()
                else {
                    return false;
                };
                let Some([a, b, c]) = points
                    .into_iter()
                    .map(|point| {
                        let projection = crate::ui::visualization::providers::geometry_projection(
                            snapshot,
                            mesh,
                            scale_selection.is_all() || composite_scales,
                        );
                        projection
                            .point(*point)
                            .and_then(|point| project_world(point, view, rect))
                    })
                    .collect::<Option<Vec<_>>>()
                    .and_then(|points| <[Pos2; 3]>::try_from(points).ok())
                else {
                    return false;
                };
                point_in_triangle(pointer, a, b, c)
            })
        })
        .map(|mesh| (mesh.phenomenon_id, mesh.realization_id, mesh.scale.clone()))
        .next_back()
}

fn point_in_triangle(point: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let cross = |left: Vec2, right: Vec2| left.x * right.y - left.y * right.x;
    let ab = b - a;
    let bc = c - b;
    let ca = a - c;
    let ap = point - a;
    let bp = point - b;
    let cp = point - c;
    let first = cross(ab, ap);
    let second = cross(bc, bp);
    let third = cross(ca, cp);
    (first >= 0.0 && second >= 0.0 && third >= 0.0)
        || (first <= 0.0 && second <= 0.0 && third <= 0.0)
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
