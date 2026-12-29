//! Reusable triangulated-surface representation for content-provided geometry.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::visualization::Dataset;
use eframe::egui::{self, Color32, Pos2, Stroke};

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
        let stroke = Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected {
                Color32::from_rgb(255, 214, 126)
            } else {
                Color32::from_rgb(105, 190, 242)
            },
        );

        let mut projected = Vec::with_capacity(mesh.snapshot.triangles.len());
        for triangle in &mesh.snapshot.triangles {
            let Some(points) = triangle
                .iter()
                .map(|&index| mesh.snapshot.vertices.get(index as usize))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let triangle = points
                .into_iter()
                .map(|point| std::array::from_fn(|axis| point[axis] + mesh.display_offset[axis]))
                .collect::<Vec<_>>();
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
            // A projected triangle collapses toward a line at grazing angles.
            // Filling these nearly zero-area polygons can produce long wedges
            // when the 2D painter blends the front and back faces together.
            if area <= 0.2 {
                continue;
            }
            projected.push((camera_depth(&world, context.view), points));
        }
        projected.sort_by(|left, right| right.0.total_cmp(&left.0));
        for (_, points) in projected {
            context
                .painter
                .add(egui::Shape::convex_polygon(points, fill, stroke));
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
