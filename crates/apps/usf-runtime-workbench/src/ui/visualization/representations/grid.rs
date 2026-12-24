//! World coordinate grid representation and its per-instance settings.
use super::{DrawContext, GridSettings, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::viewport::{project_world, ViewMode};
use crate::ui::visualization::{Dataset, DatasetKind, WorldGridLine};
use eframe::egui::{self, Color32, Stroke, Vec2};

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Grid,
    label: "World grid",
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
    ui.weak("Controls axis overlays; the Grid checkbox controls the full grid layer.");
    ui.add(
        crate::ui::slider::InfiniteSlider::new(&mut settings.opacity, 0.0..=1.0).text("Opacity"),
    );
}

fn draw(context: &mut DrawContext<'_>, settings: MethodSettings) -> Result<(), String> {
    let (Dataset::CoordinateFrame(lines), MethodSettings::Grid(settings)) =
        (&context.data.data, settings)
    else {
        return Err("Grid expects a coordinate frame dataset".into());
    };
    draw_grid(context.painter, context.rect, context.view, lines, settings);
    Ok(())
}

fn draw_grid(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &crate::ui::viewport::ViewState,
    lines: &[WorldGridLine],
    settings: GridSettings,
) {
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
            painter.line_segment(
                [start, end],
                Stroke::new(
                    width,
                    axis_color(line.axis, alpha / 255.0 * settings.opacity * line.opacity),
                ),
            );
        }
        return;
    }

    let (horizontal, vertical, labels) = match view.mode {
        ViewMode::Xy => (0, 1, ("X", "Y")),
        ViewMode::Xz => (0, 2, ("X", "Z")),
        ViewMode::Yz => (1, 2, ("Y", "Z")),
        ViewMode::Perspective => unreachable!(),
    };
    let half_height = view.range.abs().max(1.0e-3);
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
