use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, Vec2};
use usf::{
    phenomenon::PhenomenonId,
    runtime::{
        ComputedFieldSample, InspectableValue, ObservationContext, RuntimeCommand,
        UniverseSnapshot, TrajectoryKind, TrajectorySnapshot,
    },
};

use crate::viewport::{
    build_probes, project_world, screen_delta_to_world, world_grid_lines, ViewMode, ViewState,
};

const MASS_RADIUS: f32 = 8.0;
const GIZMO_WORLD_LENGTH: f64 = 1.4;
const VECTOR_GLYPH_WORLD_LENGTH: f64 = 2.0;
const GIZMO_HIT_RADIUS: f32 = 9.0;
const MIN_GIZMO_PIXELS: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
struct MassView {
    id: PhenomenonId,
    position: [f64; 3],
    velocity: [f64; 3],
    mass: f64,
}

#[derive(Clone, Debug)]
struct TranslationDrag {
    id: PhenomenonId,
    axis: usize,
    origin: [f64; 3],
    start_pointer: Pos2,
    field_value: InspectableValue,
    was_running: bool,
}

#[derive(Clone, Debug)]
enum ActiveGesture {
    Translate(TranslationDrag),
    Pan { start_pointer: Pos2, initial_center: [f64; 3], button: egui::PointerButton },
    Orbit { start_pointer: Pos2, yaw: f64, pitch: f64 },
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

pub fn draw_semantic_controls(ui: &mut egui::Ui, snapshot: &UniverseSnapshot) -> Option<PendingEdit> {
    let field = snapshot.fields.iter().find(|field| field.id == "orbital-semantics")?;
    let entry = field.entries.iter().find(|entry| entry.address == "0")?;
    let InspectableValue::Record { fields, .. } = &entry.value else { return None };
    let text = |name: &str| fields.iter().find_map(|(key, value)| {
        (key == name).then(|| if let InspectableValue::Text(text) = value { Some(text.as_str()) } else { None }).flatten()
    });
    let number = |name: &str| fields.iter().find_map(|(key, value)| {
        (key == name).then(|| if let InspectableValue::Scalar(number) = value { Some(*number) } else { None }).flatten()
    });
    ui.heading("Orbital semantics");
    ui.label(format!("Active model: {}", text("active_model").unwrap_or("unavailable")));
    ui.label(format!("Classification: {}", text("classification").unwrap_or("unavailable")));
    if let Some(ratio) = number("perturbation_ratio") { ui.label(format!("External differential influence: {ratio:.4}")); }
    ui.label(text("reason").unwrap_or("No classification reason is available."));
    if text("active_model") != Some("kepler-two-body") { return None; }
    let Some(InspectableValue::Record { fields: element_fields, .. }) = fields.iter().find_map(|(key, value)| (key == "elements").then_some(value)) else { return None };
    let conventions = fields.iter().find_map(|(key, value)| {
        (key == "angle_conventions").then_some(value)
    }).and_then(|value| if let InspectableValue::Record { fields, .. } = value { Some(fields.as_slice()) } else { None });
    let mut values: Vec<(String, String, f64)> = Vec::new();
    for (name, label) in [
        ("semi_major_axis", "Semi-major axis"),
        ("eccentricity", "Eccentricity"),
        ("inclination", "Inclination (deg)"),
        ("longitude_ascending_node", "Ascending node (deg)"),
        ("argument_periapsis", "Periapsis argument (deg)"),
        ("mean_anomaly", "Mean anomaly (deg)"),
    ] {
        let Some(value) = element_fields.iter().find_map(|(key, value)| (key == name).then(|| if let InspectableValue::Scalar(value) = value { Some(*value) } else { None }).flatten()) else { return None };
        let angular = name != "semi_major_axis" && name != "eccentricity";
        let displayed = if angular { value.to_degrees() } else { value };
        let convention = conventions.and_then(|items| items.iter().find_map(|(key, value)| {
            if key == name { if let InspectableValue::Text(text) = value { return Some(text.as_str()); } }
            None
        }));
        let display_label = if angular && convention.is_some_and(|text| text != "defined") {
            format!("{label} · {}", convention.unwrap_or_default())
        } else { label.to_owned() };
        values.push((name.to_owned(), display_label, displayed));
    }
    let mut changed = false;
    ui.separator();
    ui.label("Live controls · values update the active Phenomena");
    for (name, label, value) in &mut values {
        ui.horizontal(|ui| {
            ui.label(label.as_str());
            let range = match name.as_str() {
                "semi_major_axis" => 1.0e-6..=1.0e9,
                "eccentricity" => 0.0..=0.999_999_99,
                "inclination" => 0.0..=180.0,
                _ => -1.0e9..=1.0e9,
            };
            changed |= ui.add(egui::DragValue::new(value).speed(0.01).range(range).max_decimals(6)).changed();
        });
    }
    if !changed { return None; }
    let edited = values.into_iter().map(|(name, _, value)| {
        let angular = name != "semi_major_axis" && name != "eccentricity";
        (name, InspectableValue::Scalar(if angular { value.to_radians() } else { value }))
    }).collect();
    Some(PendingEdit {
        command: RuntimeCommand::SetFieldValue {
            field_id: field.id.clone(),
            address: entry.address.clone(),
            value: InspectableValue::Record { type_name: "OrbitalElements".into(), fields: edited },
        },
        resume_after_success: false,
    })
}

pub fn draw(
    ui: &mut egui::Ui,
    view: &mut ViewState,
    observation: &mut ObservationContext,
    snapshot: &UniverseSnapshot,
    interaction: &mut ViewportUiState,
    running: &mut bool,
) -> Option<PendingEdit> {
    draw_toolbar(ui, view);
    ui.add_space(5.0);

    let available = ui.available_size().max(Vec2::splat(1.0));
    let (response, painter) = ui.allocate_painter(available, Sense::click_and_drag().union(Sense::drag()));
    let rect = response.rect;
    painter.rect_filled(rect, 5.0, Color32::from_rgb(19, 25, 34));
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, Color32::from_rgb(60, 72, 88)),
        egui::StrokeKind::Inside,
    );

    observation.location = view.center.to_vec();
    observation.field_probes = build_probes(view, rect);

    draw_grid(&painter, rect, view);
    let masses = masses_at_scale(snapshot, observation.scale.as_deref().unwrap_or("0"));
    if view.layers.gravity_magnitude {
        draw_magnitude(&painter, rect, view, &snapshot.computed_field_samples);
    }
    if view.layers.gravity_vectors {
        draw_field_vectors(&painter, rect, view, &snapshot.computed_field_samples);
    }
    draw_trajectories(&painter, rect, view, &snapshot.trajectories, observation.selected_phenomenon);
    if view.layers.velocity_vectors {
        for mass in &masses {
            draw_vector(&painter, rect, view, mass.position, mass.velocity, Color32::from_rgb(100, 190, 245));
        }
    }
    if view.layers.point_masses {
        draw_masses(&painter, rect, view, snapshot, &masses, observation.selected_phenomenon);
    }

    let pending_edit = handle_input(
        ui,
        response,
        rect,
        view,
        observation,
        snapshot,
        interaction,
        running,
        &masses,
    );

    if let Some(ActiveGesture::Translate(drag)) = interaction.active.as_ref() {
        if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
            let delta = axis_world_delta(drag.start_pointer, pointer, drag.origin, drag.axis, view, rect);
            let candidate = std::array::from_fn(|axis| drag.origin[axis] + delta[axis]);
            if let Some(candidate_screen) = project_world(candidate, view, rect) {
                painter.line_segment(
                    [project_world(drag.origin, view, rect).unwrap_or(candidate_screen), candidate_screen],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(250, 200, 93, 150)),
                );
                painter.circle_filled(candidate_screen, MASS_RADIUS, Color32::from_rgba_unmultiplied(250, 200, 93, 140));
            }
        }
    }

    if view.layers.point_masses {
        if let Some(selected) = observation.selected_phenomenon {
        if let Some(mass) = masses.iter().find(|mass| mass.id == selected) {
            draw_gizmo(&painter, rect, view, mass.position);
        }
        }
    }

    let missing = snapshot
        .computed_field_samples
        .iter()
        .filter(|sample| sample.probe_id.is_some() && sample.result.is_err())
        .count();
    painter.text(
        rect.left_top() + Vec2::new(12.0, 10.0),
        egui::Align2::LEFT_TOP,
        format!("{} · {} probes", mode_label(view.mode), observation.field_probes.len()),
        egui::FontId::proportional(12.0),
        Color32::from_rgb(191, 204, 218),
    );
    draw_map_status(
        &painter,
        rect,
        view,
        snapshot,
        &masses,
        observation.selected_phenomenon,
    );
    if missing > 0 {
        painter.text(
            rect.right_top() + Vec2::new(-12.0, 10.0),
            egui::Align2::RIGHT_TOP,
            format!("{missing} sample errors · see inspector"),
            egui::FontId::proportional(12.0),
            Color32::from_rgb(250, 150, 130),
        );
    }
    pending_edit
}

fn draw_map_status(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    masses: &[MassView],
    selected: Option<PhenomenonId>,
) {
    let Some(value) = snapshot.fields.iter().find(|field| field.id == "orbital-semantics")
        .and_then(|field| field.entries.iter().find(|entry| entry.address == "0"))
        .map(|entry| &entry.value) else { return };
    let InspectableValue::Record { fields, .. } = value else { return };
    let text = |name: &str| fields.iter().find_map(|(key, value)| {
        if key == name { if let InspectableValue::Text(text) = value { return Some(text.as_str()); } }
        None
    });
    let ratio = fields.iter().find_map(|(key, value)| {
        if key == "perturbation_ratio" { if let InspectableValue::Scalar(value) = value { return Some(*value); } }
        None
    }).unwrap_or(0.0);
    let simulation_time = fields.iter().find_map(|(key, value)| {
        if key == "simulation_time" { if let InspectableValue::Scalar(value) = value { return Some(*value); } }
        None
    }).unwrap_or(0.0);
    if text("classification") == Some("elliptic-binary") {
        if let Some(position) = fields.iter().find_map(|(key, value)| {
            (key == "barycenter").then(|| read_vec3(value)).flatten()
        }).and_then(|position| project_world(position, view, rect)) {
            painter.circle_stroke(position, 8.0, Stroke::new(1.7, Color32::from_rgb(255, 230, 125)));
            painter.line_segment([position - Vec2::new(11.0, 0.0), position + Vec2::new(11.0, 0.0)], Stroke::new(1.4, Color32::from_rgb(255, 230, 125)));
            painter.line_segment([position - Vec2::new(0.0, 11.0), position + Vec2::new(0.0, 11.0)], Stroke::new(1.4, Color32::from_rgb(255, 230, 125)));
            painter.text(position + Vec2::new(12.0, -9.0), egui::Align2::LEFT_CENTER, "Barycenter", egui::FontId::proportional(11.0), Color32::from_rgb(255, 230, 125));
        }
    }
    painter.text(
        rect.left_top() + Vec2::new(12.0, 29.0),
        egui::Align2::LEFT_TOP,
        format!("{} · {} · Δ influence {:.3} · t = {:.3}", text("active_model").unwrap_or("model unavailable"), text("classification").unwrap_or("unclassified"), ratio, simulation_time),
        egui::FontId::proportional(12.0),
        Color32::from_rgb(225, 233, 241),
    );
    if masses.len() == 2 && text("classification") == Some("elliptic-binary") {
        let first = selected
            .and_then(|id| masses.iter().find(|mass| mass.id == id))
            .unwrap_or(&masses[0]);
        let second = masses.iter().find(|mass| mass.id != first.id).unwrap_or(&masses[1]);
        let relative_position = std::array::from_fn::<_, 3, _>(|axis| second.position[axis] - first.position[axis]);
        let relative_velocity = std::array::from_fn::<_, 3, _>(|axis| second.velocity[axis] - first.velocity[axis]);
        painter.text(
            rect.left_top() + Vec2::new(12.0, 47.0),
            egui::Align2::LEFT_TOP,
            format!(
                "Relative state · Δr ({:.3}, {:.3}, {:.3}) · Δv ({:.3}, {:.3}, {:.3})",
                relative_position[0], relative_position[1], relative_position[2],
                relative_velocity[0], relative_velocity[1], relative_velocity[2],
            ),
            egui::FontId::proportional(11.0),
            Color32::from_rgb(195, 207, 220),
        );
    }
    painter.text(
        rect.left_bottom() + Vec2::new(12.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        "Recent history  —  Short prediction  ···  One-period geometry  ━",
        egui::FontId::proportional(11.0),
        Color32::from_rgb(211, 218, 227),
    );
}

fn draw_toolbar(ui: &mut egui::Ui, view: &mut ViewState) {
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
        ui.separator();
        ui.checkbox(&mut view.layers.point_masses, "Masses");
        ui.checkbox(&mut view.layers.gravity_vectors, "Gravity");
        ui.checkbox(&mut view.layers.gravity_magnitude, "Magnitude");
        ui.checkbox(&mut view.layers.velocity_vectors, "Velocity");
        ui.checkbox(&mut view.layers.trajectory_history, "History");
        ui.checkbox(&mut view.layers.trajectory_prediction, "Prediction");
        ui.checkbox(&mut view.layers.orbital_geometry, "Orbit geometry");
    });
}

fn draw_grid(painter: &egui::Painter, rect: Rect, view: &ViewState) {
    if view.mode == ViewMode::Perspective {
        draw_world_grid(painter, rect, view);
        return;
    }

    let (horizontal_axis, vertical_axis, labels) = match view.mode {
        ViewMode::Xy => (0, 1, ("X", "Y")),
        ViewMode::Xz => (0, 2, ("X", "Z")),
        ViewMode::Yz => (1, 2, ("Y", "Z")),
        ViewMode::Perspective => unreachable!(),
    };
    let half_height = view.range.abs().max(1.0e-3);
    let half_width = half_height * (rect.width() as f64 / rect.height().max(1.0) as f64);
    let spacing = grid_spacing(half_height * 2.0);
    let h_min = view.center[horizontal_axis] - half_width;
    let h_max = view.center[horizontal_axis] + half_width;
    let v_min = view.center[vertical_axis] - half_height;
    let v_max = view.center[vertical_axis] + half_height;
    let first_h = (h_min / spacing).floor() as i64;
    let last_h = (h_max / spacing).ceil() as i64;
    let first_v = (v_min / spacing).floor() as i64;
    let last_v = (v_max / spacing).ceil() as i64;
    for index in first_h..=last_h {
        let value = index as f64 * spacing;
        let mut a = view.center;
        let mut b = view.center;
        a[horizontal_axis] = value;
        b[horizontal_axis] = value;
        a[vertical_axis] = v_min;
        b[vertical_axis] = v_max;
        if let (Some(a), Some(b)) = (project_world(a, view, rect), project_world(b, view, rect)) {
            painter.line_segment([a, b], Stroke::new(1.0, grid_color(index)));
        }
    }
    for index in first_v..=last_v {
        let value = index as f64 * spacing;
        let mut a = view.center;
        let mut b = view.center;
        a[vertical_axis] = value;
        b[vertical_axis] = value;
        a[horizontal_axis] = h_min;
        b[horizontal_axis] = h_max;
        if let (Some(a), Some(b)) = (project_world(a, view, rect), project_world(b, view, rect)) {
            painter.line_segment([a, b], Stroke::new(1.0, grid_color(index)));
        }
    }
    let origin = [0.0; 3];
    let mut x_axis = origin;
    let mut x_end = origin;
    x_axis[vertical_axis] = v_min;
    x_end[vertical_axis] = v_max;
    if let (Some(a), Some(b)) = (project_world(x_axis, view, rect), project_world(x_end, view, rect)) {
        painter.line_segment([a, b], Stroke::new(1.5, axis_color(vertical_axis, 0.75)));
    }
    let mut y_axis = origin;
    let mut y_end = origin;
    y_axis[horizontal_axis] = h_min;
    y_end[horizontal_axis] = h_max;
    if let (Some(a), Some(b)) = (project_world(y_axis, view, rect), project_world(y_end, view, rect)) {
        painter.line_segment([a, b], Stroke::new(1.5, axis_color(horizontal_axis, 0.75)));
    }
    painter.text(
        rect.right_bottom() + Vec2::new(-26.0, -22.0),
        egui::Align2::RIGHT_BOTTOM,
        labels.0,
        egui::FontId::monospace(11.0),
        axis_color(horizontal_axis, 1.0),
    );
    painter.text(
        rect.left_top() + Vec2::new(25.0, 20.0),
        egui::Align2::LEFT_TOP,
        labels.1,
        egui::FontId::monospace(11.0),
        axis_color(vertical_axis, 1.0),
    );
}

fn draw_world_grid(painter: &egui::Painter, rect: Rect, view: &ViewState) {
    for line in world_grid_lines() {
        let (Some(start), Some(end)) = (
            project_world(line.start, view, rect),
            project_world(line.end, view, rect),
        ) else {
            continue;
        };
        let (width, alpha) = if line.major { (1.8, 205.0) } else { (1.0, 82.0) };
        painter.line_segment(
            [start, end],
            Stroke::new(width, axis_color(line.axis, alpha / 255.0)),
        );
    }
}

fn grid_spacing(span: f64) -> f64 {
    let raw = (span / 10.0).max(1.0e-6);
    let magnitude = 10.0_f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|unit| unit * magnitude)
        .find(|spacing| *spacing >= raw).unwrap_or(10.0 * magnitude)
}

fn grid_color(index: i64) -> Color32 {
    if index == 0 { Color32::from_rgb(57, 69, 84) } else { Color32::from_rgb(37, 46, 59) }
}

fn masses_at_scale(snapshot: &UniverseSnapshot, scale: &str) -> Vec<MassView> {
    let Some(entry) = snapshot
        .fields
        .iter()
        .find(|field| field.id == "point-masses")
        .and_then(|field| field.entries.iter().find(|entry| entry.address == scale))
    else {
        return Vec::new();
    };
    let InspectableValue::Sequence(items) = &entry.value else {
        return Vec::new();
    };
    items.iter().filter_map(read_mass).collect()
}

fn read_mass(value: &InspectableValue) -> Option<MassView> {
    let InspectableValue::Record { fields, .. } = value else { return None };
    let id = match fields.iter().find(|(name, _)| name == "phenomenon")?.1 {
        InspectableValue::PhenomenonRef(id) => id,
        _ => return None,
    };
    let mass = match fields.iter().find(|(name, _)| name == "mass")?.1 {
        InspectableValue::Scalar(mass) => mass,
        _ => return None,
    };
    let position = read_vec3(&fields.iter().find(|(name, _)| name == "position")?.1)?;
    let velocity = read_vec3(&fields.iter().find(|(name, _)| name == "velocity")?.1)?;
    Some(MassView { id, position, velocity, mass })
}

fn read_vec3(value: &InspectableValue) -> Option<[f64; 3]> {
    let InspectableValue::Vector(values) = value else { return None };
    Some([*values.first()?, *values.get(1)?, *values.get(2)?])
}

fn draw_masses(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    masses: &[MassView],
    selected: Option<PhenomenonId>,
) {
    for mass in masses {
        let Some(position) = project_world(mass.position, view, rect) else { continue };
        let selected = selected == Some(mass.id);
        let fill = if selected { Color32::from_rgb(250, 200, 93) } else { Color32::from_rgb(92, 178, 246) };
        painter.circle_filled(position, if selected { MASS_RADIUS + 2.0 } else { MASS_RADIUS }, fill);
        painter.circle_stroke(position, MASS_RADIUS + 2.0, Stroke::new(1.5, Color32::from_rgb(10, 15, 21)));
        let name = snapshot.phenomena.iter().find(|item| item.id == mass.id).map_or_else(
            || format!("#{}", mass.id.get()),
            |item| item.name.clone(),
        );
        painter.text(position + Vec2::new(12.0, -8.0), egui::Align2::LEFT_CENTER, format!("{name} · {:.3} kg", mass.mass), egui::FontId::proportional(12.0), Color32::WHITE);
    }
}

fn draw_trajectories(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    paths: &[TrajectorySnapshot],
    selected: Option<PhenomenonId>,
) {
    for path in paths {
        let visible = match path.kind {
            TrajectoryKind::History => view.layers.trajectory_history,
            TrajectoryKind::Prediction => view.layers.trajectory_prediction,
            TrajectoryKind::Geometry => view.layers.orbital_geometry,
        };
        if !visible || path.points.len() < 2 { continue; }
        let selected_body = selected == Some(path.phenomenon_id);
        let color = match path.kind {
            TrajectoryKind::History => if selected_body { Color32::from_rgb(255, 202, 102) } else { Color32::from_rgb(70, 165, 230) },
            TrajectoryKind::Prediction => Color32::from_rgb(245, 188, 80),
            TrajectoryKind::Geometry => Color32::from_rgb(191, 122, 245),
        };
        let width = if selected_body { 2.4 } else { 1.5 };
        for pair in path.points.windows(2) {
            let Some(a) = read_vec3(&InspectableValue::Vector(pair[0].position.clone())) else { continue };
            let Some(b) = read_vec3(&InspectableValue::Vector(pair[1].position.clone())) else { continue };
            if let (Some(a), Some(b)) = (project_world(a, view, rect), project_world(b, view, rect)) {
                let stroke = Stroke::new(width, color.gamma_multiply(if path.kind == TrajectoryKind::Geometry { 0.72 } else { 1.0 }));
                if path.kind == TrajectoryKind::Prediction {
                    draw_dotted_segment(painter, a, b, stroke, 7.0);
                } else {
                    painter.line_segment([a, b], stroke);
                }
            }
        }
    }
}

fn draw_dotted_segment(painter: &egui::Painter, from: Pos2, to: Pos2, stroke: Stroke, dash: f32) {
    let delta = to - from;
    let length = delta.length();
    if length <= 0.1 { return; }
    let direction = delta / length;
    let mut distance = 0.0;
    while distance < length {
        let end = (distance + dash * 0.55).min(length);
        painter.line_segment([from + direction * distance, from + direction * end], stroke);
        distance += dash;
    }
}

fn draw_field_vectors(painter: &egui::Painter, rect: Rect, view: &ViewState, samples: &[ComputedFieldSample]) {
    for sample in successful_vectors(samples) {
        draw_vector(painter, rect, view, sample.location, sample.value, Color32::from_rgb(91, 220, 184));
    }
}

fn draw_magnitude(painter: &egui::Painter, rect: Rect, view: &ViewState, samples: &[ComputedFieldSample]) {
    let values: Vec<_> = successful_vectors(samples)
        .into_iter()
        .filter_map(|sample| {
            let magnitude = length(sample.value);
            magnitude.is_finite().then_some((sample, magnitude))
        })
        .collect();
    let Some((minimum, maximum)) = values.iter().map(|(_, magnitude)| *magnitude).fold(None::<(f64, f64)>, |range, value| {
        Some(match range { None => (value, value), Some((min, max)) => (min.min(value), max.max(value)) })
    }) else {
        return;
    };
    for (sample, magnitude) in values {
        let Some(point) = project_world(sample.location, view, rect) else { continue };
        let t = if maximum > minimum { ((magnitude - minimum) / (maximum - minimum)) as f32 } else { 0.5 };
        let color = Color32::from_rgb((45.0 + 205.0 * t) as u8, (95.0 + 70.0 * (1.0 - t)) as u8, (230.0 - 200.0 * t) as u8);
        painter.circle_filled(point, 11.0, color.gamma_multiply(0.52));
    }
    let position = rect.right_bottom() + Vec2::new(-14.0, -11.0);
    painter.text(position, egui::Align2::RIGHT_BOTTOM, format!("|g| {minimum:.2} … {maximum:.2}"), egui::FontId::monospace(11.0), Color32::WHITE);
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct VectorSample {
    probe_id: Option<u64>,
    location: [f64; 3],
    value: [f64; 3],
}

fn successful_vectors(samples: &[ComputedFieldSample]) -> Vec<VectorSample> {
    samples.iter().filter_map(|sample| {
        let probe_id = sample.probe_id?;
        let value = match sample.result.as_ref().ok()? {
            InspectableValue::Vector(values) if values.len() >= 3 => [values[0], values[1], values[2]],
            _ => return None,
        };
        Some(VectorSample {
            probe_id: Some(probe_id),
            location: read_vec3(&InspectableValue::Vector(sample.location.clone()))?,
            value,
        })
    }).collect()
}

fn draw_vector(painter: &egui::Painter, rect: Rect, view: &ViewState, origin: [f64; 3], vector: [f64; 3], color: Color32) {
    let Some(start) = project_world(origin, view, rect) else { return };
    let endpoint = vector_endpoint(origin, vector);
    if endpoint == origin { return }
    let Some(end) = project_world(endpoint, view, rect) else { return };
    if start.distance(end) <= 0.1 { return }
    painter.arrow(start, end - start, Stroke::new(1.6, color));
}

fn vector_endpoint(origin: [f64; 3], vector: [f64; 3]) -> [f64; 3] {
    let magnitude = length(vector);
    if !magnitude.is_finite() || magnitude <= 1.0e-12 {
        return origin;
    }
    std::array::from_fn(|axis| {
        origin[axis] + vector[axis] / magnitude * VECTOR_GLYPH_WORLD_LENGTH
    })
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
    masses: &[MassView],
) -> Option<PendingEdit> {
    let mut pending_edit = None;
    let pointer = ui.input(|input| input.pointer.interact_pos());
    if response.clicked() && view.layers.point_masses {
        if let Some(pointer) = pointer {
            observation.selected_phenomenon = hit_mass(pointer, masses, view, rect).map(|mass| mass.id);
        }
    }

    if response.drag_started_by(egui::PointerButton::Primary) {
        if let Some(pointer) = pointer {
            let selected_mass = observation.selected_phenomenon.filter(|_| view.layers.point_masses)
                .and_then(|id| masses.iter().find(|mass| mass.id == id));
            if let Some(mass) = selected_mass {
                if let Some(axis) = hit_gizmo(pointer, mass.position, view, rect) {
                    if let Some(field_value) = field_value(snapshot, observation.scale.as_deref().unwrap_or("0")) {
                        interaction.active = Some(ActiveGesture::Translate(TranslationDrag {
                            id: mass.id,
                            axis,
                            origin: mass.position,
                            start_pointer: pointer,
                            field_value,
                            was_running: *running,
                        }));
                        *running = false;
                    }
                }
            }
            if interaction.active.is_none() {
                interaction.active = Some(match view.mode {
                    ViewMode::Perspective => ActiveGesture::Orbit { start_pointer: pointer, yaw: view.yaw, pitch: view.pitch },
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
                let (cancelled, primary_down) = ui.input(|input| (
                    input.key_pressed(egui::Key::Escape),
                    input.pointer.button_down(egui::PointerButton::Primary),
                ));
                let released = response.drag_stopped_by(egui::PointerButton::Primary);
                let lost_capture = !primary_down && !released;
                if released || cancelled || lost_capture {
                    let mut edit_queued = false;
                    if released && !cancelled && !lost_capture {
                        if let Some(pointer_now) = pointer_now {
                            let delta = axis_world_delta(drag.start_pointer, pointer_now, drag.origin, drag.axis, view, rect);
                            let candidate = std::array::from_fn(|axis| drag.origin[axis] + delta[axis]);
                            if let Some(value) = replace_mass_position(drag.field_value, drag.id, candidate) {
                                edit_queued = true;
                                pending_edit = Some(PendingEdit {
                                    command: RuntimeCommand::SetFieldValue {
                                        field_id: "point-masses".into(),
                                        address: observation.scale.clone().unwrap_or_else(|| "0".into()),
                                        value,
                                    },
                                    resume_after_success: drag.was_running,
                                });
                            }
                        }
                    }
                    if drag.was_running && !edit_queued { *running = true; }
                    interaction.active = None;
                }
            }
            ActiveGesture::Pan { start_pointer, initial_center, button } => {
                let (cancelled, button_down) = ui.input(|input| (
                    input.key_pressed(egui::Key::Escape),
                    input.pointer.button_down(button),
                ));
                let released = response.drag_stopped_by(button);
                if cancelled {
                    view.center = initial_center;
                    interaction.active = None;
                } else {
                    if button_down || released {
                        if let Some(pointer_now) = pointer_now {
                            let delta = pointer_now - start_pointer;
                            let world = screen_delta_to_world(delta, view, rect);
                            view.center = std::array::from_fn(|axis| initial_center[axis] - world[axis]);
                        }
                    }
                    if released || !button_down { interaction.active = None; }
                }
            }
            ActiveGesture::Orbit { start_pointer, yaw, pitch } => {
                let (cancelled, primary_down) = ui.input(|input| (
                    input.key_pressed(egui::Key::Escape),
                    input.pointer.button_down(egui::PointerButton::Primary),
                ));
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
                                view.center = std::array::from_fn(|axis| view.center[axis] - world[axis]);
                            }
                        }
                    }
                    if released || !primary_down { interaction.active = None; }
                }
            }
        }
    }

    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let factor = (-scroll as f64 * 0.0015).exp().clamp(0.5, 2.0);
            if view.mode == ViewMode::Perspective { view.distance = (view.distance * factor).clamp(0.1, 1.0e6); }
            else { view.range = (view.range * factor).clamp(0.01, 1.0e6); }
        }
    }
    pending_edit
}

fn field_value(snapshot: &UniverseSnapshot, scale: &str) -> Option<InspectableValue> {
    snapshot.fields.iter().find(|field| field.id == "point-masses")?
        .entries.iter().find(|entry| entry.address == scale).map(|entry| entry.value.clone())
}

fn replace_mass_position(mut field: InspectableValue, id: PhenomenonId, position: [f64; 3]) -> Option<InspectableValue> {
    let InspectableValue::Sequence(items) = &mut field else { return None };
    let item = items.iter_mut().find(|item| read_mass(item).is_some_and(|mass| mass.id == id))?;
    let InspectableValue::Record { fields, .. } = item else { return None };
    let (_, value) = fields.iter_mut().find(|(name, _)| name == "position")?;
    *value = InspectableValue::Vector(position.to_vec());
    Some(field)
}

fn hit_mass<'a>(pointer: Pos2, masses: &'a [MassView], view: &ViewState, rect: Rect) -> Option<&'a MassView> {
    masses.iter().filter_map(|mass| project_world(mass.position, view, rect).map(|position| (mass, position)))
        .filter(|(_, position)| position.distance(pointer) <= MASS_RADIUS + 5.0)
        .min_by(|(_, a), (_, b)| a.distance(pointer).total_cmp(&b.distance(pointer)))
        .map(|(mass, _)| mass)
}

fn hit_gizmo(pointer: Pos2, origin: [f64; 3], view: &ViewState, rect: Rect) -> Option<usize> {
    visible_axes(view.mode).into_iter().filter_map(|axis| {
        let (start, end, enabled) = axis_projection(origin, axis, view, rect);
        if !enabled { return None }
        (distance_to_segment(pointer, start, end) <= GIZMO_HIT_RADIUS).then_some(axis)
    }).min_by(|a, b| {
        let (a_start, a_end, _) = axis_projection(origin, *a, view, rect);
        let (b_start, b_end, _) = axis_projection(origin, *b, view, rect);
        distance_to_segment(pointer, a_start, a_end).total_cmp(&distance_to_segment(pointer, b_start, b_end))
    })
}

fn axis_projection(origin: [f64; 3], axis: usize, view: &ViewState, rect: Rect) -> (Pos2, Pos2, bool) {
    let Some(start) = project_world(origin, view, rect) else { return (rect.center(), rect.center(), false) };
    let mut endpoint = origin;
    endpoint[axis] += GIZMO_WORLD_LENGTH;
    let Some(end) = project_world(endpoint, view, rect) else { return (start, start, false) };
    (start, end, start.distance(end) >= MIN_GIZMO_PIXELS)
}

fn axis_world_delta(start_pointer: Pos2, pointer: Pos2, origin: [f64; 3], axis: usize, view: &ViewState, rect: Rect) -> [f64; 3] {
    let (start, end, enabled) = axis_projection(origin, axis, view, rect);
    if !enabled { return [0.0; 3] }
    let projected_axis = end - start;
    let projected_world_unit = projected_axis / GIZMO_WORLD_LENGTH as f32;
    let denominator = projected_world_unit.length_sq();
    if denominator <= 1.0e-6 { return [0.0; 3] }
    let pixels = pointer - start_pointer;
    let amount = pixels.dot(projected_world_unit) / denominator;
    let mut delta = [0.0; 3];
    delta[axis] = amount as f64;
    delta
}

fn distance_to_segment(point: Pos2, start: Pos2, end: Pos2) -> f32 {
    let segment = end - start;
    let length_sq = segment.length_sq();
    if length_sq <= 1.0e-6 { return point.distance(start) }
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
    match axis { 0 => Color32::from_rgba_unmultiplied(242, 98, 91, (255.0 * alpha) as u8), 1 => Color32::from_rgba_unmultiplied(108, 220, 148, (255.0 * alpha) as u8), _ => Color32::from_rgba_unmultiplied(102, 158, 255, (255.0 * alpha) as u8) }
}

fn length(vector: [f64; 3]) -> f64 { (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt() }

fn mode_label(mode: ViewMode) -> &'static str { match mode { ViewMode::Xy => "XY", ViewMode::Xz => "XZ", ViewMode::Yz => "YZ", ViewMode::Perspective => "Perspective 3D" } }

#[cfg(test)]
mod tests {
    use super::{axis_projection, axis_world_delta, hit_gizmo, successful_vectors, vector_endpoint, VectorSample};
    use crate::viewport::{ViewMode, ViewState};
    use eframe::egui::{pos2, vec2, Rect};
    use usf::runtime::{ComputedFieldSample, InspectableValue};

    fn sample(id: Option<u64>, location: [f64; 3], result: Result<Vec<f64>, &str>) -> ComputedFieldSample {
        ComputedFieldSample {
            field_id: "gravity".into(),
            source_field_id: "masses".into(),
            field_name: "Gravity".into(),
            description: String::new(),
            address: "0".into(),
            location: location.to_vec(),
            probe_id: id,
            result: result.map(InspectableValue::Vector).map_err(str::to_owned),
        }
    }

    #[test]
    fn sample_presentation_correlates_by_probe_id_and_skips_errors() {
        let samples = vec![
            sample(None, [99.0, 0.0, 0.0], Ok(vec![0.0, 0.0, 1.0])),
            sample(Some(4), [2.0, 0.0, 0.0], Ok(vec![0.0, -1.0, 0.0])),
            sample(Some(2), [1.0, 0.0, 0.0], Err("invalid")),
            sample(Some(9), [0.0, 0.0, 0.0], Ok(vec![1.0, 0.0, 0.0])),
        ];
        let vectors = successful_vectors(&samples);
        assert_eq!(vectors, vec![
            VectorSample { probe_id: Some(4), location: [2.0, 0.0, 0.0], value: [0.0, -1.0, 0.0] },
            VectorSample { probe_id: Some(9), location: [0.0, 0.0, 0.0], value: [1.0, 0.0, 0.0] },
        ]);
    }

    #[test]
    fn vector_glyph_endpoint_is_a_world_space_direction_and_length() {
        let origin = [2.0, 3.0, 4.0];
        let endpoint = vector_endpoint(origin, [0.0, 3.0, 4.0]);
        assert_eq!(endpoint[0], origin[0]);
        assert!(endpoint[1] > origin[1]);
        assert!(endpoint[2] > origin[2]);
        assert!((super::length([
            endpoint[0] - origin[0],
            endpoint[1] - origin[1],
            endpoint[2] - origin[2],
        ]) - 2.0).abs() < 1.0e-12);
    }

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
}
