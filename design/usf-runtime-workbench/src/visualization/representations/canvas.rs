//! Shared world canvas. Providers decode snapshots; renderers consume typed data.
use super::{paths, vectors, GridSettings, MethodSettings, PointSettings, ScalarSettings};
use crate::{
    viewport::{project_world, ViewMode, ViewState},
    visualization::{
        providers::provide, Dataset, VisualizationData, WorldGridLine, WorldPoint, WorldSample,
    },
};
use eframe::egui::{self, Color32, Rect, Stroke, Vec2};
use usf::{
    phenomenon::PhenomenonId,
    runtime::{ObservationContext, UniverseSnapshot},
};

#[derive(Clone, Debug)]
pub struct InteractivePoint {
    pub point: WorldPoint,
    pub radius_pixels: f32,
}
#[derive(Default)]
pub struct CanvasOutput {
    pub points: Vec<InteractivePoint>,
    pub errors: Vec<String>,
}

/// Shared by Universe and later inspection panes; each pane supplies its own view.
pub fn draw_instances(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
) -> CanvasOutput {
    let mut output = CanvasOutput::default();
    for instance in &view.instances {
        if !instance.visible {
            continue;
        }
        let result = provide(snapshot, observation, &instance.provider).and_then(|data| {
            instance.validate(&data)?;
            draw_data(
                painter,
                rect,
                view,
                &data,
                instance.settings,
                observation.selected_phenomenon,
                &mut output.points,
            )?;
            Ok(())
        });
        if let Err(error) = result {
            output.errors.push(error);
        }
    }
    output
}

pub fn draw_data(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    data: &VisualizationData,
    settings: MethodSettings,
    selected: Option<PhenomenonId>,
    points: &mut Vec<InteractivePoint>,
) -> Result<(), String> {
    match (&data.data, settings) {
        (Dataset::CoordinateFrame(lines), MethodSettings::Grid(settings)) => {
            draw_grid(painter, rect, view, lines, settings)
        }
        (Dataset::WorldPoints(values), MethodSettings::Points(settings)) => {
            draw_points(
                painter,
                rect,
                view,
                values,
                settings,
                selected,
                data.declared_unit.as_deref(),
            );
            points.extend(values.iter().cloned().map(|point| InteractivePoint {
                point,
                radius_pixels: settings.radius_pixels,
            }));
        }
        (Dataset::WorldVectors(values), MethodSettings::Vectors(settings)) => {
            vectors::draw(painter, rect, view, values, settings)
        }
        (Dataset::WorldScalars(values), MethodSettings::Scalars(settings)) => draw_scalars(
            painter,
            rect,
            view,
            values,
            settings,
            &data.label,
            data.declared_unit.as_deref(),
        ),
        (Dataset::Trajectories(values), MethodSettings::Paths(settings)) => {
            paths::draw(painter, rect, view, values, settings, selected)
        }
        _ => return Err("This method is not supported on a world canvas".into()),
    }
    Ok(())
}

pub fn is_canvas_method(method: super::MethodId) -> bool {
    matches!(
        method,
        super::MethodId::Grid
            | super::MethodId::Points
            | super::MethodId::Vectors
            | super::MethodId::Scalars
            | super::MethodId::Paths
    )
}

pub fn value_label(value: f64, declared_unit: Option<&str>) -> String {
    match declared_unit {
        Some(unit) if !unit.is_empty() => format!("{value:.3} {unit}"),
        _ => format!("{value:.3}"),
    }
}

fn draw_points(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    points: &[WorldPoint],
    settings: PointSettings,
    selected: Option<PhenomenonId>,
    unit: Option<&str>,
) {
    for point in points {
        let Some(position) = project_world(point.position, view, rect) else {
            continue;
        };
        let is_selected = selected.is_some() && selected == point.phenomenon_id;
        let fill = if is_selected {
            Color32::from_rgb(250, 200, 93)
        } else {
            Color32::from_rgb(92, 178, 246)
        };
        let radius = settings.radius_pixels;
        painter.circle_filled(position, radius + if is_selected { 2.0 } else { 0.0 }, fill);
        painter.circle_stroke(
            position,
            radius + 2.0,
            Stroke::new(1.5, Color32::from_rgb(10, 15, 21)),
        );
        if settings.labels {
            let label = point
                .weight
                .map(|value| format!("{} · {}", point.label, value_label(value, unit)))
                .unwrap_or_else(|| point.label.clone());
            painter.text(
                position + Vec2::new(radius + 4.0, -8.0),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(12.0),
                Color32::WHITE,
            );
        }
    }
}

fn draw_scalars(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    samples: &[WorldSample<f64>],
    settings: ScalarSettings,
    label: &str,
    unit: Option<&str>,
) {
    let [minimum, maximum] = settings.range;
    for sample in samples {
        let Ok(value) = sample.value else { continue };
        if !value.is_finite() {
            continue;
        }
        let Some(point) = project_world(sample.position, view, rect) else {
            continue;
        };
        let t = if maximum > minimum {
            ((value - minimum) / (maximum - minimum)).clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        let color = Color32::from_rgb(
            (45.0 + 205.0 * t) as u8,
            (95.0 + 70.0 * (1.0 - t)) as u8,
            (230.0 - 200.0 * t) as u8,
        );
        painter.circle_filled(point, settings.radius_pixels, color.gamma_multiply(0.65));
    }
    painter.text(
        rect.right_bottom() + Vec2::new(-14.0, -11.0),
        egui::Align2::RIGHT_BOTTOM,
        format!(
            "{label} · {} … {} ({})",
            value_label(minimum, unit),
            value_label(maximum, unit),
            unit.unwrap_or("unitless")
        ),
        egui::FontId::monospace(11.0),
        Color32::WHITE,
    );
}

fn draw_grid(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    lines: &[WorldGridLine],
    settings: GridSettings,
) {
    if view.mode == ViewMode::Perspective {
        draw_world_grid(painter, rect, view, lines, settings);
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
            painter.line_segment(
                [a, b],
                Stroke::new(1.0, grid_color(index).gamma_multiply(settings.opacity)),
            );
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
            painter.line_segment(
                [a, b],
                Stroke::new(1.0, grid_color(index).gamma_multiply(settings.opacity)),
            );
        }
    }
    if !settings.axes {
        return;
    }
    let origin = [0.0; 3];
    let mut x_axis = origin;
    let mut x_end = origin;
    x_axis[vertical_axis] = v_min;
    x_end[vertical_axis] = v_max;
    if let (Some(a), Some(b)) = (
        project_world(x_axis, view, rect),
        project_world(x_end, view, rect),
    ) {
        painter.line_segment(
            [a, b],
            Stroke::new(1.5, axis_color(vertical_axis, settings.opacity)),
        );
    }
    let mut y_axis = origin;
    let mut y_end = origin;
    y_axis[horizontal_axis] = h_min;
    y_end[horizontal_axis] = h_max;
    if let (Some(a), Some(b)) = (
        project_world(y_axis, view, rect),
        project_world(y_end, view, rect),
    ) {
        painter.line_segment(
            [a, b],
            Stroke::new(1.5, axis_color(horizontal_axis, settings.opacity)),
        );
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

fn draw_world_grid(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    lines: &[WorldGridLine],
    settings: GridSettings,
) {
    for line in lines {
        if line.major && !settings.axes {
            continue;
        }
        let (Some(start), Some(end)) = (
            project_world(line.start, view, rect),
            project_world(line.end, view, rect),
        ) else {
            continue;
        };
        let (width, alpha) = if line.major {
            (1.8, 205.0)
        } else {
            (1.0, 82.0)
        };
        painter.line_segment(
            [start, end],
            Stroke::new(
                width,
                axis_color(line.axis, alpha / 255.0 * settings.opacity),
            ),
        );
    }
}

fn grid_spacing(span: f64) -> f64 {
    let raw = (span / 10.0).max(1.0e-6);
    let magnitude = 10.0_f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|unit| unit * magnitude)
        .find(|spacing| *spacing >= raw)
        .unwrap_or(10.0 * magnitude)
}

fn grid_color(index: i64) -> Color32 {
    if index == 0 {
        Color32::from_rgb(57, 69, 84)
    } else {
        Color32::from_rgb(37, 46, 59)
    }
}

fn axis_color(axis: usize, alpha: f32) -> Color32 {
    match axis {
        0 => Color32::from_rgba_unmultiplied(242, 98, 91, (255.0 * alpha) as u8),
        1 => Color32::from_rgba_unmultiplied(108, 220, 148, (255.0 * alpha) as u8),
        _ => Color32::from_rgba_unmultiplied(102, 158, 255, (255.0 * alpha) as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        session::WorkbenchSession,
        visualization::{
            providers::{ProviderId, ProviderRequest},
            representations::{MethodId, VectorSettings, ViewInstance},
        },
    };
    use eframe::egui::{pos2, vec2};

    fn render(view: &ViewState) -> (usize, CanvasOutput) {
        let session = WorkbenchSession::new(usf_poc::gravity_poc(), 42);
        let snapshot = session.observe();
        let original = snapshot.clone();
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let painter = ctx.layer_painter(egui::LayerId::background());
        let output = draw_instances(
            &painter,
            Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)),
            view,
            &snapshot,
            session.context(),
        );
        let mut frame = ctx.end_pass();
        frame.textures_delta.clear();
        assert_eq!(snapshot, original);
        (frame.shapes.len(), output)
    }

    #[test]
    fn hidden_grid_dispatch_draws_no_grid_axes_or_labels_in_any_projection() {
        for mode in [
            ViewMode::Xy,
            ViewMode::Xz,
            ViewMode::Yz,
            ViewMode::Perspective,
        ] {
            let mut view = ViewState::default();
            view.mode = mode;
            view.instances
                .retain(|instance| instance.provider.id == ProviderId::CoordinateFrame);
            let (visible_shapes, output) = render(&view);
            assert!(visible_shapes > 0);
            assert!(output.errors.is_empty());
            view.instances[0].visible = false;
            let (hidden_shapes, output) = render(&view);
            assert_eq!(hidden_shapes, 0, "{mode:?}");
            assert!(output.points.is_empty());
            assert!(output.errors.is_empty());
        }
    }

    #[test]
    fn incompatible_settings_are_reported_without_drawing_or_panicking() {
        let mut view = ViewState::default();
        view.instances = vec![ViewInstance::new(
            ProviderRequest::new(ProviderId::CoordinateFrame),
            MethodId::Grid,
        )
        .unwrap()];
        view.instances[0].settings = MethodSettings::Vectors(VectorSettings::default());
        let (shapes, output) = render(&view);
        assert_eq!(shapes, 0);
        assert_eq!(output.errors.len(), 1);
    }

    #[test]
    fn only_visible_point_instances_supply_selection_targets_with_source_identity() {
        let mut view = ViewState::default();
        view.instances
            .retain(|instance| instance.provider.id == ProviderId::PointMasses);
        let (_, visible) = render(&view);
        assert!(!visible.points.is_empty());
        assert!(visible.points.iter().all(|target| matches!(&target.point.source,
            crate::visualization::SourceIdentity::StoredField { field_id, address } if field_id == "point-masses" && address == "0")));
        view.instances[0].visible = false;
        let (_, hidden) = render(&view);
        assert!(hidden.points.is_empty());
    }

    #[test]
    fn point_value_labels_use_only_declared_units() {
        assert_eq!(value_label(3.0, None), "3.000");
        assert_eq!(value_label(3.0, Some("content-unit")), "3.000 content-unit");
    }
}
