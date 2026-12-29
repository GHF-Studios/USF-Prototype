//! Reusable triangulated-surface representation for content-provided geometry.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::visualization::Dataset;
use eframe::egui::{self, Color32, Stroke};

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

        for triangle in &mesh.snapshot.triangles {
            let Some(points) = triangle
                .iter()
                .map(|&index| mesh.snapshot.vertices.get(index as usize))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let Some(points) = points
                .into_iter()
                .map(|point| {
                    let position =
                        std::array::from_fn(|axis| point[axis] + mesh.display_offset[axis]);
                    crate::ui::viewport::project_world(position, context.view, context.rect)
                })
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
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
