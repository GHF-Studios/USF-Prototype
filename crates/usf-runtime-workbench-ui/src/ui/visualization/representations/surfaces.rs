//! Reusable triangulated-surface representation for content-provided geometry.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::visualization::Dataset;
use eframe::egui::{self, Color32, Pos2, Stroke};
use std::collections::BTreeMap;

const MIN_PROJECTED_FILL_THICKNESS: f32 = 0.75;

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Surfaces,
    label: "Surfaces",
    accepts: super::super::DatasetKind::SpatialGeometry,
    defaults,
    draw,
    show_settings,
};

fn defaults() -> MethodSettings {
    MethodSettings::Surfaces
}

fn show_settings(_: &mut egui::Ui, _: &mut MethodSettings) {}

fn draw(context: &mut DrawContext<'_>, _: MethodSettings) -> Result<(), String> {
    let Dataset::SpatialGeometry(meshes) = &context.data.data else {
        return Err("Surfaces expects spatial geometry".into());
    };

    for mesh in meshes {
        let selected = context.selected == Some(mesh.snapshot.phenomenon_id);
        let fill = if selected {
            Color32::from_rgba_unmultiplied(255, 195, 86, 145)
        } else {
            Color32::from_rgba_unmultiplied(77, 161, 219, 108)
        };
        let edge_stroke = Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected {
                Color32::from_rgb(255, 214, 126)
            } else {
                Color32::from_rgb(105, 190, 242)
            },
        );

        let mut projected = Vec::with_capacity(mesh.snapshot.triangles.len());
        let mut edges = BTreeMap::<(u32, u32), ([f64; 3], [f64; 3], Vec<[f64; 3]>)>::new();
        for triangle in &mesh.snapshot.triangles {
            let [ia, ib, ic] = *triangle;
            let (Some(a), Some(b), Some(c)) = (
                mesh.snapshot.vertices.get(ia as usize),
                mesh.snapshot.vertices.get(ib as usize),
                mesh.snapshot.vertices.get(ic as usize),
            ) else {
                continue;
            };
            let offset = |point: &[f64; 3]| {
                std::array::from_fn(|axis| point[axis] + mesh.display_offset[axis])
            };
            let triangle = [offset(a), offset(b), offset(c)];
            let normal = face_normal(&triangle);
            if normal.iter().all(|value| *value == 0.0) {
                continue;
            }
            for (index_a, index_b, point_a, point_b) in [
                (ia, ib, triangle[0], triangle[1]),
                (ib, ic, triangle[1], triangle[2]),
                (ic, ia, triangle[2], triangle[0]),
            ] {
                let (key, start, end) = if index_a <= index_b {
                    ((index_a, index_b), point_a, point_b)
                } else {
                    ((index_b, index_a), point_b, point_a)
                };
                edges
                    .entry(key)
                    .and_modify(|(_, _, adjacent_normals)| adjacent_normals.push(normal))
                    .or_insert((start, end, vec![normal]));
            }
            let world = clip_near_plane(&triangle, context.view);
            if world.len() < 3 {
                continue;
            }
            let Some(points) = world
                .iter()
                .copied()
                .map(|point| crate::ui::viewport::project_world(point, context.view, context.rect))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let area = projected_area(&points);
            // A face viewed edge-on can still have a large area because one
            // projected edge is very long. Reject thin fills by their width,
            // not just by total area, while retaining the actual mesh edges.
            if area <= 0.2 || projected_fill_thickness(&points) < MIN_PROJECTED_FILL_THICKNESS {
                continue;
            }
            projected.push((camera_depth(&world, context.view), points));
        }
        projected.sort_by(|left, right| right.0.total_cmp(&left.0));
        for (_, points) in projected {
            context
                .painter
                .add(egui::Shape::convex_polygon(points, fill, Stroke::NONE));
        }
        for (_, (start, end, adjacent_normals)) in edges {
            let is_feature_edge = adjacent_normals.len() == 1
                || adjacent_normals.iter().enumerate().any(|(index, normal)| {
                    adjacent_normals[index + 1..]
                        .iter()
                        .any(|other| dot(*normal, *other).abs() < 0.999)
                });
            if !is_feature_edge {
                continue;
            }
            let Some((start, end)) = clip_edge_near_plane(start, end, context.view) else {
                continue;
            };
            let (Some(start), Some(end)) = (
                crate::ui::viewport::project_world(start, context.view, context.rect),
                crate::ui::viewport::project_world(end, context.view, context.rect),
            ) else {
                continue;
            };
            context.painter.line_segment([start, end], edge_stroke);
        }
        if let Some(center) = mesh.snapshot.vertices.first().and_then(|_| {
            let center = mesh
                .snapshot
                .vertices
                .iter()
                .fold([0.0; 3], |mut sum, point| {
                    for axis in 0..3 {
                        sum[axis] += point[axis] / mesh.snapshot.vertices.len() as f64;
                    }
                    sum
                });
            let center = std::array::from_fn(|axis| center[axis] + mesh.display_offset[axis]);
            crate::ui::viewport::project_world(center, context.view, context.rect)
        }) {
            context.painter.text(
                center,
                egui::Align2::CENTER_BOTTOM,
                format!("{} · S{}", mesh.snapshot.name, mesh.snapshot.scale),
                egui::FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }
    Ok(())
}

fn face_normal(triangle: &[[f64; 3]; 3]) -> [f64; 3] {
    let first: [f64; 3] = std::array::from_fn(|axis| triangle[1][axis] - triangle[0][axis]);
    let second: [f64; 3] = std::array::from_fn(|axis| triangle[2][axis] - triangle[0][axis]);
    let normal = [
        first[1] * second[2] - first[2] * second[1],
        first[2] * second[0] - first[0] * second[2],
        first[0] * second[1] - first[1] * second[0],
    ];
    let length = dot(normal, normal).sqrt();
    if length.is_finite() && length > f64::EPSILON {
        normal.map(|value| value / length)
    } else {
        [0.0; 3]
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn projected_area(points: &[Pos2]) -> f32 {
    if points.len() < 3 {
        return 0.0;
    }
    let twice_area = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .map(|(a, b)| a.x * b.y - a.y * b.x)
        .sum::<f32>();
    twice_area.abs() * 0.5
}

fn projected_fill_thickness(points: &[Pos2]) -> f32 {
    let longest_edge = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .map(|(a, b)| a.distance(*b))
        .fold(0.0_f32, f32::max);
    if longest_edge > 0.0 {
        projected_area(points) / longest_edge
    } else {
        0.0
    }
}

fn camera_depth(points: &[[f64; 3]], view: &crate::ui::viewport::ViewState) -> f64 {
    let center = points.iter().fold([0.0; 3], |mut sum, point| {
        for axis in 0..3 {
            sum[axis] += point[axis] / points.len() as f64;
        }
        sum
    });
    match view.mode {
        crate::ui::viewport::ViewMode::Xy => center[2],
        crate::ui::viewport::ViewMode::Xz => center[1],
        crate::ui::viewport::ViewMode::Yz => center[0],
        crate::ui::viewport::ViewMode::Perspective => {
            let forward = crate::ui::viewport::camera_basis(view).2;
            (0..3)
                .map(|axis| (center[axis] - view.position[axis]) * forward[axis])
                .sum()
        }
    }
}

fn clip_near_plane(triangle: &[[f64; 3]], view: &crate::ui::viewport::ViewState) -> Vec<[f64; 3]> {
    if view.mode != crate::ui::viewport::ViewMode::Perspective {
        return triangle.to_vec();
    }
    const NEAR_PLANE: f64 = 0.1;
    let forward = crate::ui::viewport::camera_basis(view).2;
    let depth = |point: [f64; 3]| {
        (0..3)
            .map(|axis| (point[axis] - view.position[axis]) * forward[axis])
            .sum::<f64>()
    };
    let mut clipped = Vec::with_capacity(4);
    for index in 0..triangle.len() {
        let current = triangle[index];
        let next = triangle[(index + 1) % triangle.len()];
        let current_depth = depth(current);
        let next_depth = depth(next);
        let current_inside = current_depth >= NEAR_PLANE;
        let next_inside = next_depth >= NEAR_PLANE;
        if current_inside {
            clipped.push(current);
        }
        if current_inside != next_inside {
            let t = (NEAR_PLANE - current_depth) / (next_depth - current_depth);
            clipped.push(std::array::from_fn(|axis| {
                current[axis] + (next[axis] - current[axis]) * t
            }));
        }
    }
    clipped
}

fn clip_edge_near_plane(
    mut start: [f64; 3],
    mut end: [f64; 3],
    view: &crate::ui::viewport::ViewState,
) -> Option<([f64; 3], [f64; 3])> {
    if view.mode != crate::ui::viewport::ViewMode::Perspective {
        return Some((start, end));
    }
    const NEAR_PLANE: f64 = 0.1;
    let forward = crate::ui::viewport::camera_basis(view).2;
    let depth = |point: [f64; 3]| {
        (0..3)
            .map(|axis| (point[axis] - view.position[axis]) * forward[axis])
            .sum::<f64>()
    };
    let start_depth = depth(start);
    let end_depth = depth(end);
    if start_depth < NEAR_PLANE && end_depth < NEAR_PLANE {
        return None;
    }
    if (start_depth < NEAR_PLANE) != (end_depth < NEAR_PLANE) {
        let t = (NEAR_PLANE - start_depth) / (end_depth - start_depth);
        let intersection = std::array::from_fn(|axis| start[axis] + (end[axis] - start[axis]) * t);
        if start_depth < NEAR_PLANE {
            start = intersection;
        } else {
            end = intersection;
        }
    }
    Some((start, end))
}
