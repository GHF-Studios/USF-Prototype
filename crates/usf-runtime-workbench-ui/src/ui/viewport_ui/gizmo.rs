use crate::ui::viewport::{ViewMode, ViewState, project_world};
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke};

const WORLD_LENGTH: f64 = 1.4;
const HIT_RADIUS: f32 = 9.0;
const MIN_PIXELS: f32 = 10.0;

pub(super) fn draw(painter: &Painter, rect: Rect, view: &ViewState, origin: [f64; 3]) {
    for axis in visible_axes(view.mode) {
        let (start, end, enabled) = axis_projection(origin, axis, view, rect);
        let color = axis_color(axis, if enabled { 1.0 } else { 0.35 });
        painter.arrow(start, end - start, Stroke::new(2.5, color));
    }
}

pub(super) fn hit(pointer: Pos2, origin: [f64; 3], view: &ViewState, rect: Rect) -> Option<usize> {
    visible_axes(view.mode)
        .into_iter()
        .filter_map(|axis| {
            let (start, end, enabled) = axis_projection(origin, axis, view, rect);
            if !enabled {
                return None;
            }
            (distance_to_segment(pointer, start, end) <= HIT_RADIUS).then_some(axis)
        })
        .min_by(|a, b| {
            let (a_start, a_end, _) = axis_projection(origin, *a, view, rect);
            let (b_start, b_end, _) = axis_projection(origin, *b, view, rect);
            distance_to_segment(pointer, a_start, a_end)
                .total_cmp(&distance_to_segment(pointer, b_start, b_end))
        })
}

pub(super) fn world_delta(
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
    let projected_world_unit = projected_axis / WORLD_LENGTH as f32;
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
    endpoint[axis] += WORLD_LENGTH;
    let Some(end) = project_world(endpoint, view, rect) else {
        return (start, start, false);
    };
    (start, end, start.distance(end) >= MIN_PIXELS)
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
