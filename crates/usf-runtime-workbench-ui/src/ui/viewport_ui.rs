use crate::runtime::{
    InspectableValue, ObservationContext, RuntimeAccess, RuntimeCommand, ScaleSelection,
    SpatialGeometrySnapshot, UniverseSnapshot,
};
use eframe::egui::{self, Color32, Pos2, Rect, Response, Stroke, Vec2};
use usf_core::phenomenon::{PhenomenonId, RealizationId};

use crate::ui::{
    canvas_navigation,
    viewport::{
        ViewMode, ViewState, place_camera_on_boom, project_world, screen_delta_to_world,
        translate_camera_rig,
    },
};

mod gizmo;
mod picking;

const POINT_RADIUS: f32 = 8.0;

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
    // Reserve the workspace before laying out local controls; the canvas uses the remainder.
    ui.set_min_size(ui.available_size());
    ui.add_space(5.0);

    let frame = crate::ui::viewport_canvas::begin(
        ui,
        view,
        crate::ui::viewport_canvas::Interaction::Tools,
        snapshot,
        observation,
        providers,
    );
    let rect = frame.rect;
    let response = &frame.response;
    let painter = &frame.painter;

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
                scale: item.point.scale.clone(),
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
            let delta = gizmo::world_delta(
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
            gizmo::draw(&painter, rect, view, point.position);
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
    draw_scale_context_hud(&painter, rect, snapshot, observation, view);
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

fn draw_scale_context_hud(
    painter: &egui::Painter,
    rect: Rect,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    view: &ViewState,
) {
    if observation.scale.is_all() {
        let active_scale = view
            .chart_anchor
            .and_then(|anchor| crate::ui::scale_navigation::chart_scale(snapshot, anchor));
        let label = active_scale.map_or_else(
            || "Composite view".to_owned(),
            |scale| format!("Composite · anchor S{scale}"),
        );
        painter.text(
            rect.left_top() + Vec2::new(12.0, 28.0),
            egui::Align2::LEFT_TOP,
            label,
            egui::FontId::proportional(11.0),
            Color32::from_rgb(154, 177, 198),
        );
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
            if let Some((id, realization_id, scale)) =
                picking::hit_geometry(pointer, geometry, &observation.scale, snapshot, view, rect)
            {
                observation.selected_phenomenon = Some(id);
                observation.selected_realization = realization_id;
                observation.scale = ScaleSelection::Specific(scale);
            } else {
                if let Some(point) = picking::hit_point(pointer, points, view, rect) {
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
                if let Some(axis) = gizmo::hit(pointer, mass.position, view, rect) {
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
                            let delta = gizmo::world_delta(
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

fn mode_label(mode: ViewMode) -> &'static str {
    match mode {
        ViewMode::Xy => "XY",
        ViewMode::Xz => "XZ",
        ViewMode::Yz => "YZ",
        ViewMode::Perspective => "Perspective 3D",
    }
}
