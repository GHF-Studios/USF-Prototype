//! Reusable triangulated-surface representation for content-provided geometry.
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::visualization::Dataset;
use eframe::egui::{self, Color32};
use std::collections::BTreeMap;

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
        if !mesh.projection.visible {
            continue;
        }
        let selected = context.selected == Some(mesh.snapshot.phenomenon_id)
            && context
                .selected_realization
                .is_none_or(|id| mesh.snapshot.realization_id == Some(id));
        let fill = if selected {
            Color32::from_rgba_unmultiplied(255, 195, 86, 145)
        } else {
            Color32::from_rgba_unmultiplied(77, 161, 219, 108)
        };
        let edge = if selected {
            Color32::from_rgb(255, 214, 126)
        } else {
            Color32::from_rgb(105, 190, 242)
        };

        let mut edges = BTreeMap::<(u32, u32), ([f64; 3], [f64; 3], Vec<[f64; 3]>)>::new();
        for indices in &mesh.snapshot.triangles {
            let [ia, ib, ic] = *indices;
            let Some(points) = [ia, ib, ic]
                .into_iter()
                .map(|index| {
                    mesh.snapshot
                        .vertices
                        .get(index as usize)
                        .and_then(|point| mesh.projection.point(*point))
                })
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let [a, b, c] = <[[f64; 3]; 3]>::try_from(points).expect("three projected vertices");
            let points = [a, b, c];
            let normal = face_normal(&points);
            if normal.iter().all(|value| *value == 0.0) {
                continue;
            }
            let colors = [ia, ib, ic].map(|index| {
                let base = mesh
                    .snapshot
                    .vertex_colors
                    .get(index as usize)
                    .map(|rgba| Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]))
                    .unwrap_or(fill);
                if selected {
                    selected_tint(base)
                } else {
                    base
                }
            });
            context.surfaces.triangle(points, colors);
            for (index_a, index_b, start, end) in [
                (ia, ib, points[0], points[1]),
                (ib, ic, points[1], points[2]),
                (ic, ia, points[2], points[0]),
            ] {
                let (key, start, end) = if index_a <= index_b {
                    ((index_a, index_b), start, end)
                } else {
                    ((index_b, index_a), end, start)
                };
                edges
                    .entry(key)
                    .and_modify(|(_, _, adjacent_normals)| adjacent_normals.push(normal))
                    .or_insert((start, end, vec![normal]));
            }
        }

        for (_, (start, end, adjacent_normals)) in edges {
            let is_feature_edge = adjacent_normals.len() == 1
                || adjacent_normals.iter().enumerate().any(|(index, normal)| {
                    adjacent_normals[index + 1..]
                        .iter()
                        .any(|other| dot(*normal, *other).abs() < 0.999)
                });
            if is_feature_edge {
                context
                    .surfaces
                    .edge(start, end, edge, if selected { 2.0 } else { 1.0 });
            }
        }

        let show_label = !context.view.composite_scales
            || context
                .view
                .observed_scale
                .specific()
                .is_none_or(|scale| mesh.snapshot.scale == scale);
        if show_label && !mesh.snapshot.vertices.is_empty() {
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
            if let Some(center) = mesh.projection.point(center) {
                context.surfaces.label(
                    center,
                    format!("{} · S{}", mesh.snapshot.name, mesh.snapshot.scale),
                );
            }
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

fn selected_tint(color: Color32) -> Color32 {
    let mix =
        |channel: u8, highlight: u8| ((u16::from(channel) * 2 + u16::from(highlight)) / 3) as u8;
    Color32::from_rgba_unmultiplied(
        mix(color.r(), 255),
        mix(color.g(), 195),
        mix(color.b(), 86),
        color.a().max(145),
    )
}
