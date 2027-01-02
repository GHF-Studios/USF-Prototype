//! World coordinate grid representation and its per-instance settings.
use super::{DrawContext, GridSettings, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::viewport::{
    camera_basis, project_world, project_world_in_rebased_chart, vertical_fov_radians, ViewMode,
};
use crate::ui::visualization::{Dataset, DatasetKind, WorldGridLine};
use egui::{self, Color32, Pos2, Stroke, Vec2};
use std::collections::{BTreeMap, HashSet};

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Grid,
    label: "Grid",
    accepts: DatasetKind::CoordinateFrame,
    defaults,
    draw,
    show_settings,
};

fn defaults() -> MethodSettings {
    MethodSettings::Grid(GridSettings {
        axes: true,
        opacity: 0.7,
    })
}

fn show_settings(ui: &mut egui::Ui, settings: &mut MethodSettings) {
    let MethodSettings::Grid(settings) = settings else {
        return;
    };
    ui.checkbox(&mut settings.axes, "Axes and labels");
    ui.add(crate::ui::slider::ValueSlider::new(&mut settings.opacity, 0.0..=1.0).text("Opacity"));
}

fn draw(context: &mut DrawContext<'_>, settings: MethodSettings) -> Result<(), String> {
    let (Dataset::CoordinateFrame(lines), MethodSettings::Grid(settings)) =
        (&context.data.data, settings)
    else {
        return Err("Grid expects a coordinate frame dataset".into());
    };
    draw_grid(
        context.painter,
        context.rect,
        context.view,
        lines,
        settings,
        context.observation.is_composite(),
    );
    Ok(())
}

fn draw_grid(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &crate::ui::viewport::ViewState,
    lines: &[WorldGridLine],
    settings: GridSettings,
    composite: bool,
) {
    if composite {
        draw_composite_grid(painter, rect, view, lines, settings);
        return;
    }
    if view.mode == ViewMode::Perspective {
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
            if screen_segment_visible(rect, start, end) {
                painter.line_segment(
                    [start, end],
                    Stroke::new(
                        width,
                        axis_color(line.axis, alpha / 255.0 * settings.opacity * line.opacity),
                    ),
                );
            }
        }
        return;
    }

    let (horizontal, vertical, labels) = match view.mode {
        ViewMode::Xy => (0, 1, ("X", "Y")),
        ViewMode::Xz => (0, 2, ("X", "Z")),
        ViewMode::Yz => (1, 2, ("Y", "Z")),
        ViewMode::Perspective => unreachable!(),
    };
    let half_height = view.effective_view_range();
    let half_width = half_height * (rect.width() as f64 / rect.height().max(1.0) as f64);
    let spacing = grid_spacing(half_height * 2.0);
    let h_min = view.position[horizontal] - half_width;
    let h_max = view.position[horizontal] + half_width;
    let v_min = view.position[vertical] - half_height;
    let v_max = view.position[vertical] + half_height;
    for index in (h_min / spacing).floor() as i64..=(h_max / spacing).ceil() as i64 {
        let value = index as f64 * spacing;
        let mut a = view.position;
        let mut b = view.position;
        a[horizontal] = value;
        b[horizontal] = value;
        a[vertical] = v_min;
        b[vertical] = v_max;
        if let (Some(a), Some(b)) = (project_world(a, view, rect), project_world(b, view, rect)) {
            painter.line_segment(
                [a, b],
                Stroke::new(1.0, grid_color(index).gamma_multiply(settings.opacity)),
            );
        }
    }
    for index in (v_min / spacing).floor() as i64..=(v_max / spacing).ceil() as i64 {
        let value = index as f64 * spacing;
        let mut a = view.position;
        let mut b = view.position;
        a[vertical] = value;
        b[vertical] = value;
        a[horizontal] = h_min;
        b[horizontal] = h_max;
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
    let mut a = origin;
    let mut b = origin;
    a[vertical] = v_min;
    b[vertical] = v_max;
    if let (Some(a), Some(b)) = (project_world(a, view, rect), project_world(b, view, rect)) {
        painter.line_segment(
            [a, b],
            Stroke::new(1.5, axis_color(vertical, settings.opacity)),
        );
    }
    let mut a = origin;
    let mut b = origin;
    a[horizontal] = h_min;
    b[horizontal] = h_max;
    if let (Some(a), Some(b)) = (project_world(a, view, rect), project_world(b, view, rect)) {
        painter.line_segment(
            [a, b],
            Stroke::new(1.5, axis_color(horizontal, settings.opacity)),
        );
    }
    painter.text(
        rect.right_bottom() + Vec2::new(-26.0, -22.0),
        egui::Align2::RIGHT_BOTTOM,
        labels.0,
        egui::FontId::monospace(11.0),
        axis_color(horizontal, 1.0),
    );
    painter.text(
        rect.left_top() + Vec2::new(25.0, 20.0),
        egui::Align2::LEFT_TOP,
        labels.1,
        egui::FontId::monospace(11.0),
        axis_color(vertical, 1.0),
    );
}

fn draw_composite_grid(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &crate::ui::viewport::ViewState,
    lines: &[WorldGridLine],
    settings: GridSettings,
) {
    let mut by_scale = BTreeMap::<i8, Vec<&WorldGridLine>>::new();
    for line in lines {
        by_scale.entry(line.scale_offset).or_default().push(line);
    }
    let mut seen = HashSet::with_capacity(lines.len());
    let active_scale = view.focus_address.scale().exponent();
    for (offset, level_lines) in by_scale {
        let factor = 10.0_f64.powi(i32::from(offset));
        let scale = active_scale + offset;
        let depth = (35 - i32::from(scale)).clamp(0, 70) as f32 / 70.0;
        let scale_hue = egui::epaint::Hsva::new(depth * 0.78, 0.72, 0.9, 1.0);
        let scale_opacity = projected_scale_opacity(view, rect, factor, offset);
        if scale_opacity <= 0.01 {
            continue;
        }
        let basis = (view.mode == ViewMode::Perspective).then(|| camera_basis(view));
        for line in level_lines {
            if line.major && !settings.axes {
                continue;
            }
            let (Some(start), Some(end)) = (
                project_world_in_rebased_chart(
                    line.start,
                    view,
                    rect,
                    line.chart_anchor,
                    factor,
                    basis.as_ref(),
                ),
                project_world_in_rebased_chart(
                    line.end,
                    view,
                    rect,
                    line.chart_anchor,
                    factor,
                    basis.as_ref(),
                ),
            ) else {
                continue;
            };
            if start.distance_sq(end) < 0.25 || !screen_segment_visible(rect, start, end) {
                continue;
            }
            let key = screen_segment_key(start, end);
            if !seen.insert(key) {
                continue;
            }
            let (width, alpha) = if line.major {
                (1.8, 205.0)
            } else {
                (1.0, 82.0)
            };
            // The ladder is complete in data, but only levels whose projected
            // chunk size is legible should remain visible.
            let line_opacity = (settings.opacity * line.opacity * scale_opacity).clamp(0.0, 1.0);
            painter.line_segment(
                [start, end],
                Stroke::new(
                    width + 1.5,
                    Color32::from_black_alpha((line_opacity * 255.0) as u8),
                ),
            );
            painter.line_segment(
                [start, end],
                Stroke::new(
                    width,
                    egui::Color32::from(egui::epaint::Hsva {
                        a: alpha / 255.0 * line_opacity,
                        ..scale_hue
                    }),
                ),
            );
        }
    }
}

fn projected_scale_opacity(
    view: &crate::ui::viewport::ViewState,
    rect: egui::Rect,
    factor: f64,
    offset: i8,
) -> f32 {
    if offset == 0 {
        return 1.0;
    }
    let projected_chunk = match view.mode {
        ViewMode::Perspective => {
            let focal = rect.height() as f64 / (2.0 * (vertical_fov_radians(view) / 2.0).tan());
            focal * 8.0 * factor / view.effective_boom_length().max(1.0e-3)
        }
        ViewMode::Xy | ViewMode::Xz | ViewMode::Yz => {
            rect.height() as f64 * 8.0 * factor / (2.0 * view.effective_view_range())
        }
    };
    if !projected_chunk.is_finite() || projected_chunk <= 0.0 {
        return 0.0;
    }
    let max_chunk = f64::from(rect.width().max(rect.height()).max(1.0)) * 1.25;
    smoothstep(0.25, 1.25, projected_chunk)
        * (1.0 - smoothstep(max_chunk * 0.6, max_chunk * 1.4, projected_chunk))
}

fn smoothstep(start: f64, end: f64, value: f64) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

fn screen_segment_key(start: Pos2, end: Pos2) -> [i32; 4] {
    let point = |point: Pos2| {
        [
            (point.x * 2.0).round() as i32,
            (point.y * 2.0).round() as i32,
        ]
    };
    let [sx, sy] = point(start);
    let [ex, ey] = point(end);
    if (sx, sy) <= (ex, ey) {
        [sx, sy, ex, ey]
    } else {
        [ex, ey, sx, sy]
    }
}

fn screen_segment_visible(rect: egui::Rect, start: Pos2, end: Pos2) -> bool {
    rect.intersects(egui::Rect::from_two_pos(start, end).expand(1.0))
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
