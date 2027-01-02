//! Reusable triangulated-surface representation for content-provided geometry.
use std::borrow::Cow;

use super::depth_surface::ApertureVolume;
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::visualization::Dataset;
use egui::{self, Color32};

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
    let started = std::time::Instant::now();
    let Dataset::SpatialGeometry(meshes) = &context.data.data else {
        return Err("Surfaces expects spatial geometry".into());
    };
    let input_triangles = meshes
        .iter()
        .map(|mesh| mesh.snapshot.triangles.len())
        .sum::<usize>();
    let input_edges = meshes
        .iter()
        .map(|mesh| mesh.topology.len())
        .sum::<usize>();
    let initial_triangles = context.surfaces.triangles.len();
    let initial_edges = context.surfaces.edges.len();
    let camera_basis = crate::ui::viewport::camera_basis(context.view);

    for mesh in meshes {
        if !mesh.projection.visible {
            continue;
        }
        if !mesh_bounds_visible(mesh, context.view, context.rect, &camera_basis) {
            continue;
        }
        let selected = context.selected == Some(mesh.snapshot.phenomenon_id)
            && context
                .selected_realization
                .is_none_or(|id| mesh.snapshot.realization_id == Some(id));
        // Make the actual filled mesh identify its scale. A large hue step
        // keeps adjacent levels distinct in the composite view; edge lines
        // retain their own neutral styling below.
        let fill = scale_mesh_color(&mesh.snapshot.scale);
        let edge = if selected {
            Color32::from_rgb(255, 214, 126)
        } else {
            Color32::from_rgb(105, 190, 242)
        };
        let child_aperture = child_aperture(context, mesh, meshes);
        let strip_is_renderable = mesh.snapshot.child_transition_strip.as_ref().is_some_and(
            |strip| !strip.triangles.is_empty() && !strip.target_vertices.is_empty(),
        );
        let aperture = if mesh.transition_strip {
            child_aperture
        } else {
            let replacement = strip_is_renderable
                .then(|| {
                    mesh.snapshot
                        .child_transition_strip
                        .as_ref()
                        .and_then(|strip| strip.replacement_bounds)
                        .and_then(bounds_aperture)
                })
                .flatten();
            if child_aperture.is_some() {
                replacement.or(child_aperture)
            } else {
                None
            }
        };
        let (presentation_vertices, presentation_triangles):
            (Cow<'_, [[f64; 3]]>, &[[u32; 3]]) = match mesh
                .snapshot
                .parent_morph
                .as_ref()
                .filter(|morph| morph.source_vertices.len() == morph.target_vertices.len())
            {
                Some(morph) => {
                    let progress =
                        context.scale_transition.progress_from_parent(morph.parent_scale);
                    let vertices = morph
                        .source_vertices
                        .iter()
                        .zip(morph.target_vertices.iter())
                        .map(|(source, target)| {
                            std::array::from_fn(|axis| {
                                source[axis] + (target[axis] - source[axis]) * progress
                            })
                        })
                        .collect();
                    (Cow::Owned(vertices), morph.triangles.as_ref())
                }
                None => (
                    Cow::Borrowed(mesh.snapshot.vertices.as_ref()),
                    mesh.snapshot.triangles.as_ref(),
                ),
            };
        let mut submitted_triangles = 0;
        let projected_vertices = presentation_vertices
            .iter()
            .map(|point| mesh.projection.point(*point))
            .collect::<Vec<_>>();
        let screen_vertices = projected_vertices
            .iter()
            .map(|point| {
                point.and_then(|point| {
                    crate::ui::viewport::project_world_with_basis(
                        point,
                        context.view,
                        context.rect,
                        Some(&camera_basis),
                    )
                })
            })
            .collect::<Vec<_>>();
        let mut face_normals = vec![None; presentation_triangles.len()];
        let mut normal_ready = vec![false; presentation_triangles.len()];

        for (triangle_index, [ia, ib, ic]) in presentation_triangles.iter().copied().enumerate() {
            if let [Some(screen_a), Some(screen_b), Some(screen_c)] =
                [ia, ib, ic].map(|index| screen_vertices.get(index as usize).copied().flatten())
            {
                if !triangle_intersects_rect(screen_a, screen_b, screen_c, context.rect) {
                    continue;
                }
            }
            let (Some(a), Some(b), Some(c)) = (
                projected_vertices.get(ia as usize).copied().flatten(),
                projected_vertices.get(ib as usize).copied().flatten(),
                projected_vertices.get(ic as usize).copied().flatten(),
            ) else {
                continue;
            };
            let (Some(chart_a), Some(chart_b), Some(chart_c)) = (
                presentation_vertices.get(ia as usize).copied(),
                presentation_vertices.get(ib as usize).copied(),
                presentation_vertices.get(ic as usize).copied(),
            ) else {
                continue;
            };
            let points = [a, b, c];
            let normal = face_normal(&[a, b, c]);
            if !normal.iter().any(|value| *value != 0.0) {
                normal_ready[triangle_index] = true;
                continue;
            }
            face_normals[triangle_index] = Some(normal);
            normal_ready[triangle_index] = true;
            let chart_points = [chart_a, chart_b, chart_c];
            let colors = [ia, ib, ic].map(|index| {
                let authored = mesh
                    .snapshot
                    .vertex_colors
                    .get(index as usize)
                    .map(|rgba| Color32::from_rgb(rgba[0], rgba[1], rgba[2]));
                let base = authored.map_or(fill, |color| blend(color, fill, 0.72));
                if selected {
                    selected_tint(base)
                } else {
                    base
                }
            });
            if let Some(aperture) = aperture {
                for fragment in clip_triangle_outside_aperture(chart_points, points, colors, aperture) {
                    for index in 1..fragment.len() - 1 {
                        context.surfaces.triangle(
                            [fragment[0].view, fragment[index].view, fragment[index + 1].view],
                            [fragment[0].color, fragment[index].color, fragment[index + 1].color],
                        );
                        submitted_triangles += 1;
                    }
                }
            } else {
                context.surfaces.triangle(points, colors);
                submitted_triangles += 1;
            }
        }

        for edge_topology in mesh.topology.iter() {
            let [ia, ib] = edge_topology.vertices;
            let (screen_start, screen_end) = (
                screen_vertices.get(ia as usize).copied().flatten(),
                screen_vertices.get(ib as usize).copied().flatten(),
            );
            if let (Some(screen_start), Some(screen_end)) = (screen_start, screen_end) {
                if !segment_intersects_rect(screen_start, screen_end, context.rect) {
                    continue;
                }
            }
            let (Some(start), Some(end), Some(chart_start), Some(chart_end)) = (
                projected_vertices.get(ia as usize).copied().flatten(),
                projected_vertices.get(ib as usize).copied().flatten(),
                presentation_vertices.get(ia as usize).copied(),
                presentation_vertices.get(ib as usize).copied(),
            ) else {
                continue;
            };
            let mut first_normal = None;
            let mut is_feature_edge = false;
            for triangle_index in edge_topology.adjacent_triangles.iter() {
                let Some(normal) = cached_face_normal(
                    *triangle_index as usize,
                    presentation_triangles,
                    &projected_vertices,
                    &mut face_normals,
                    &mut normal_ready,
                ) else {
                    continue;
                };
                if first_normal.is_some_and(|first| dot(first, normal).abs() < 0.999) {
                    is_feature_edge = true;
                    break;
                }
                first_normal = Some(normal);
            }
            is_feature_edge |= edge_topology.adjacent_triangles.len() == 1;
            if is_feature_edge {
                if let Some(aperture) = aperture {
                    for (fragment_start, fragment_end) in
                        clip_segment_outside_aperture(chart_start, chart_end, start, end, aperture)
                    {
                        context.surfaces.edge(
                            fragment_start.view,
                            fragment_end.view,
                            edge,
                            if selected { 2.0 } else { 1.0 },
                        );
                    }
                } else {
                    context.surfaces.edge(start, end, edge, if selected { 2.0 } else { 1.0 });
                }
            }
        }

        let show_label = !context.observation.is_composite()
            || context
                .observation
                .scale
                .specific()
                .is_none_or(|scale| mesh.snapshot.scale == scale);
        if show_label && !mesh.transition_strip && !mesh.snapshot.vertices.is_empty() {
            let center = presentation_vertices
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

        let aperture_description = match (&mesh.child_region, aperture) {
            (Some(region), Some(_)) => format!(
                "R{:?} c={:?} h={:?} active",
                region.realization_id, region.center, region.half_extent
            ),
            (Some(region), None) => format!(
                "R{:?} c={:?} h={:?} inactive ({})",
                region.realization_id,
                region.center,
                region.half_extent,
                aperture_inactive_reason(context, mesh, meshes),
            ),
            (None, _) => "none".into(),
        };
        context.surfaces.diagnostics.push(format!(
            "S{} R{:?} address={:?} samples={:?} vertices={} triangles={}->{} projection_steps={} aperture={}",
            mesh.snapshot.scale,
            mesh.snapshot.realization_id,
            mesh.snapshot.realization_address,
            mesh.snapshot.sampling_divisions,
            mesh.snapshot.vertices.len(),
            mesh.snapshot.triangles.len(),
            submitted_triangles,
            mesh.projection.steps.len(),
            aperture_description,
        ));
    }
    context.surfaces.diagnostics.push(format!(
        "Surface composition: {:.2} ms, {} models, {} source triangles, {} source edges, {} submitted triangles, {} submitted edges",
        started.elapsed().as_secs_f64() * 1_000.0,
        meshes.len(),
        input_triangles,
        input_edges,
        context.surfaces.triangles.len().saturating_sub(initial_triangles),
        context.surfaces.edges.len().saturating_sub(initial_edges),
    ));
    Ok(())
}

fn aperture_inactive_reason(
    context: &DrawContext<'_>,
    parent: &crate::ui::visualization::SpatialGeometry,
    meshes: &[crate::ui::visualization::SpatialGeometry],
) -> &'static str {
    if !context.observation.is_composite() {
        return "single-scale view";
    }
    let Some(region) = &parent.child_region else {
        return "no child relation";
    };
    let Some(child) = meshes
        .iter()
        .find(|mesh| mesh.snapshot.realization_id == Some(region.realization_id))
    else {
        return "child mesh absent";
    };
    if child.snapshot.triangles.is_empty() {
        "child has no surface"
    } else {
        "invalid aperture transform"
    }
}

fn scale_mesh_color(scale: &str) -> Color32 {
    let exponent = scale.parse::<i32>().unwrap_or_default();
    let hue = (exponent * 137).rem_euclid(360) as f32;
    let saturation = 0.78;
    let value = 0.9;
    let chroma = value * saturation;
    let intermediate = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let (red, green, blue) = match (hue / 60.0) as u8 {
        0 => (chroma, intermediate, 0.0),
        1 => (intermediate, chroma, 0.0),
        2 => (0.0, chroma, intermediate),
        3 => (0.0, intermediate, chroma),
        4 => (intermediate, 0.0, chroma),
        _ => (chroma, 0.0, intermediate),
    };
    let offset = value - chroma;
    Color32::from_rgb(
        ((red + offset) * 255.0).round() as u8,
        ((green + offset) * 255.0).round() as u8,
        ((blue + offset) * 255.0).round() as u8,
    )
}

fn blend(base: Color32, overlay: Color32, overlay_weight: f32) -> Color32 {
    let channel = |base: u8, overlay: u8| {
        (f32::from(base) * (1.0 - overlay_weight) + f32::from(overlay) * overlay_weight).round()
            as u8
    };
    Color32::from_rgb(
        channel(base.r(), overlay.r()),
        channel(base.g(), overlay.g()),
        channel(base.b(), overlay.b()),
    )
}

fn mesh_bounds_visible(
    mesh: &crate::ui::visualization::SpatialGeometry,
    view: &crate::ui::viewport::ViewState,
    rect: egui::Rect,
    basis: &crate::ui::viewport::CameraBasis,
) -> bool {
    let Some([minimum, maximum]) = mesh.snapshot.local_bounds else {
        return true;
    };
    let projected_corners = std::array::from_fn::<_, 8, _>(|corner| {
        let point = std::array::from_fn(|axis| {
            if corner & (1 << axis) == 0 {
                minimum[axis]
            } else {
                maximum[axis]
            }
        });
        mesh.projection.point(point)
    });
    let Some(projected_corners) = projected_corners.into_iter().collect::<Option<Vec<_>>>() else {
        return false;
    };
    let camera_corners = projected_corners
        .iter()
        .map(|point| {
            let relative = std::array::from_fn::<_, 3, _>(|axis| point[axis] - view.position[axis]);
            [dot(relative, basis.0), dot(relative, basis.1), dot(relative, basis.2)]
        })
        .collect::<Vec<_>>();
    if outside_camera_frustum(&camera_corners, view, rect) {
        return false;
    }

    let mut bounds = egui::Rect::NOTHING;
    for point in projected_corners {
        let Some(screen) = crate::ui::viewport::project_world_with_basis(
            point,
            view,
            rect,
            Some(basis),
        ) else {
            // A box that crosses the camera plane can cover the whole viewport;
            // the 3D frustum test above already ruled out wholly hidden boxes.
            return true;
        };
        bounds.extend_with(screen);
    }
    bounds.intersects(rect)
}

fn outside_camera_frustum(
    corners: &[[f64; 3]],
    view: &crate::ui::viewport::ViewState,
    rect: egui::Rect,
) -> bool {
    const FAR: f64 = 1.0e6;
    let near = crate::ui::viewport::camera_near_clip_distance(view);
    let aspect = f64::from(rect.width() / rect.height().max(1.0));
    let planes: [[f64; 4]; 6] = match view.mode {
        crate::ui::viewport::ViewMode::Perspective => {
            let tangent = (crate::ui::viewport::vertical_fov_radians(view) * 0.5).tan();
            [
                [0.0, 0.0, 1.0, -near],
                [0.0, 0.0, -1.0, FAR],
                [1.0, 0.0, tangent * aspect, 0.0],
                [-1.0, 0.0, tangent * aspect, 0.0],
                [0.0, 1.0, tangent, 0.0],
                [0.0, -1.0, tangent, 0.0],
            ]
        }
        _ => {
            let half_height = view.effective_view_range().clamp(1.0e-3, FAR);
            let half_width = half_height * aspect;
            [
                [0.0, 0.0, 1.0, -near],
                [0.0, 0.0, -1.0, FAR],
                [1.0, 0.0, 0.0, half_width],
                [-1.0, 0.0, 0.0, half_width],
                [0.0, 1.0, 0.0, half_height],
                [0.0, -1.0, 0.0, half_height],
            ]
        }
    };
    planes.iter().any(|plane| {
        corners.iter().all(|point| {
            plane[0] * point[0]
                + plane[1] * point[1]
                + plane[2] * point[2]
                + plane[3]
                < 0.0
        })
    })
}

fn triangle_intersects_rect(a: egui::Pos2, b: egui::Pos2, c: egui::Pos2, rect: egui::Rect) -> bool {
    let min_x = a.x.min(b.x).min(c.x);
    let max_x = a.x.max(b.x).max(c.x);
    let min_y = a.y.min(b.y).min(c.y);
    let max_y = a.y.max(b.y).max(c.y);
    max_x >= rect.left() && min_x <= rect.right() && max_y >= rect.top() && min_y <= rect.bottom()
}

fn segment_intersects_rect(start: egui::Pos2, end: egui::Pos2, rect: egui::Rect) -> bool {
    let min_x = start.x.min(end.x);
    let max_x = start.x.max(end.x);
    let min_y = start.y.min(end.y);
    let max_y = start.y.max(end.y);
    max_x >= rect.left() && min_x <= rect.right() && max_y >= rect.top() && min_y <= rect.bottom()
}

#[derive(Clone, Copy)]
struct ApertureVertex {
    chart: [f64; 3],
    view: [f64; 3],
    color: Color32,
}

fn aperture_local(point: [f64; 3], aperture: ApertureVolume) -> [f64; 3] {
    let offset = std::array::from_fn::<_, 3, _>(|axis| point[axis] - aperture.center[axis]);
    std::array::from_fn(|row| {
        (0..3)
            .map(|column| aperture.world_to_local[row][column] * offset[column])
            .sum()
    })
}

fn clip_aperture_polygon(
    polygon: Vec<ApertureVertex>,
    aperture: ApertureVolume,
    axis: usize,
    boundary: f64,
    keep_greater: bool,
) -> Vec<ApertureVertex> {
    if polygon.is_empty() {
        return polygon;
    }
    let coordinate = |vertex: ApertureVertex| aperture_local(vertex.chart, aperture)[axis];
    let inside = |vertex: ApertureVertex| {
        let value = coordinate(vertex);
        if keep_greater { value >= boundary } else { value <= boundary }
    };
    let mut output = Vec::with_capacity(polygon.len() + 1);
    let mut previous = *polygon.last().unwrap();
    let mut previous_inside = inside(previous);
    for current in polygon {
        let current_inside = inside(current);
        if current_inside != previous_inside {
            let first = coordinate(previous);
            let second = coordinate(current);
            let fraction = ((boundary - first) / (second - first)).clamp(0.0, 1.0);
            output.push(interpolate_aperture_vertex(previous, current, fraction));
        }
        if current_inside {
            output.push(current);
        }
        previous = current;
        previous_inside = current_inside;
    }
    output
}

fn interpolate_aperture_vertex(
    first: ApertureVertex,
    second: ApertureVertex,
    fraction: f64,
) -> ApertureVertex {
    let point = |a: [f64; 3], b: [f64; 3]| {
        std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * fraction)
    };
    let channel = |a: u8, b: u8| {
        (f64::from(a) + (f64::from(b) - f64::from(a)) * fraction).round() as u8
    };
    ApertureVertex {
        chart: point(first.chart, second.chart),
        view: point(first.view, second.view),
        color: Color32::from_rgba_unmultiplied(
            channel(first.color.r(), second.color.r()),
            channel(first.color.g(), second.color.g()),
            channel(first.color.b(), second.color.b()),
            channel(first.color.a(), second.color.a()),
        ),
    }
}

fn clip_triangle_outside_aperture(
    chart: [[f64; 3]; 3],
    view: [[f64; 3]; 3],
    colors: [Color32; 3],
    aperture: ApertureVolume,
) -> Vec<Vec<ApertureVertex>> {
    let mut inside = chart
        .into_iter()
        .zip(view)
        .zip(colors)
        .map(|((chart, view), color)| ApertureVertex { chart, view, color })
        .collect::<Vec<_>>();
    let mut outside_parts = Vec::new();
    for axis in 0..3 {
        let low_outside = clip_aperture_polygon(inside.clone(), aperture, axis, -1.0, false);
        if low_outside.len() >= 3 {
            outside_parts.push(low_outside);
        }
        inside = clip_aperture_polygon(inside, aperture, axis, -1.0, true);

        let high_outside = clip_aperture_polygon(inside.clone(), aperture, axis, 1.0, true);
        if high_outside.len() >= 3 {
            outside_parts.push(high_outside);
        }
        inside = clip_aperture_polygon(inside, aperture, axis, 1.0, false);
    }
    outside_parts
}

fn partition_segment(
    start: ApertureVertex,
    end: ApertureVertex,
    aperture: ApertureVolume,
    axis: usize,
    boundary: f64,
    inside_greater: bool,
) -> (Option<(ApertureVertex, ApertureVertex)>, Option<(ApertureVertex, ApertureVertex)>) {
    let start_value = aperture_local(start.chart, aperture)[axis];
    let end_value = aperture_local(end.chart, aperture)[axis];
    let inside = |value: f64| if inside_greater { value >= boundary } else { value <= boundary };
    match (inside(start_value), inside(end_value)) {
        (true, true) => (Some((start, end)), None),
        (false, false) => (None, Some((start, end))),
        (start_inside, _) => {
            let fraction = ((boundary - start_value) / (end_value - start_value)).clamp(0.0, 1.0);
            let intersection = interpolate_aperture_vertex(start, end, fraction);
            if start_inside {
                (Some((start, intersection)), Some((intersection, end)))
            } else {
                (Some((intersection, end)), Some((start, intersection)))
            }
        }
    }
}

fn clip_segment_outside_aperture(
    chart_start: [f64; 3],
    chart_end: [f64; 3],
    view_start: [f64; 3],
    view_end: [f64; 3],
    aperture: ApertureVolume,
) -> Vec<(ApertureVertex, ApertureVertex)> {
    let start = ApertureVertex { chart: chart_start, view: view_start, color: Color32::WHITE };
    let end = ApertureVertex { chart: chart_end, view: view_end, color: Color32::WHITE };
    let mut remaining = Some((start, end));
    let mut outside_parts = Vec::new();
    for axis in 0..3 {
        for (boundary, inside_greater) in [(-1.0, true), (1.0, false)] {
            let Some((start, end)) = remaining else { break };
            let (inside, outside) = partition_segment(
                start,
                end,
                aperture,
                axis,
                boundary,
                inside_greater,
            );
            if let Some(outside) = outside {
                outside_parts.push(outside);
            }
            remaining = inside;
        }
    }
    outside_parts
}

fn child_aperture(
    context: &DrawContext<'_>,
    parent: &crate::ui::visualization::SpatialGeometry,
    meshes: &[crate::ui::visualization::SpatialGeometry],
) -> Option<ApertureVolume> {
    if !context.observation.is_composite() {
        return None;
    }
    let region = parent.child_region.as_ref()?;
    let child = meshes
        .iter()
        .find(|mesh| mesh.snapshot.realization_id == Some(region.realization_id))?;
    // Never cut the parent surface unless the replacement can itself be
    // presented in this view. This keeps missing or invalid child mappings
    // from opening a hole that is filled only by the transition strip.
    if !child.projection.visible || child.snapshot.triangles.is_empty() {
        return None;
    }
    if region
        .center
        .iter()
        .chain(region.half_extent.iter())
        .chain(region.basis.iter().flatten())
        .any(|value| !value.is_finite())
        || region.half_extent.iter().any(|value| *value <= 0.0)
    {
        return None;
    }
    let mut parent_half_axes = [[0.0; 3]; 3];
    for (column, parent_axis) in parent_half_axes.iter_mut().enumerate() {
        *parent_axis =
            std::array::from_fn(|row| region.basis[row][column] * region.half_extent[column]);
    }
    let axes =
        std::array::from_fn(|row| std::array::from_fn(|column| parent_half_axes[column][row]));
    Some(ApertureVolume {
        center: region.center,
        world_to_local: inverse_basis(axes)?,
    })
}

fn bounds_aperture(bounds: [[f64; 3]; 2]) -> Option<ApertureVolume> {
    let [minimum, maximum] = bounds;
    let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let half_extent = std::array::from_fn::<_, 3, _>(|axis| (maximum[axis] - minimum[axis]) * 0.5);
    if half_extent
        .iter()
        .any(|value| !value.is_finite() || *value <= f64::EPSILON)
    {
        return None;
    }
    Some(ApertureVolume {
        center,
        world_to_local: [
            [half_extent[0].recip(), 0.0, 0.0],
            [0.0, half_extent[1].recip(), 0.0],
            [0.0, 0.0, half_extent[2].recip()],
        ],
    })
}

fn inverse_basis(matrix: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let determinant = matrix[0][0] * (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1])
        - matrix[0][1] * (matrix[1][0] * matrix[2][2] - matrix[1][2] * matrix[2][0])
        + matrix[0][2] * (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]);
    if !determinant.is_finite() || determinant.abs() <= f64::EPSILON {
        return None;
    }
    let inverse = [
        [
            matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1],
            matrix[0][2] * matrix[2][1] - matrix[0][1] * matrix[2][2],
            matrix[0][1] * matrix[1][2] - matrix[0][2] * matrix[1][1],
        ],
        [
            matrix[1][2] * matrix[2][0] - matrix[1][0] * matrix[2][2],
            matrix[0][0] * matrix[2][2] - matrix[0][2] * matrix[2][0],
            matrix[0][2] * matrix[1][0] - matrix[0][0] * matrix[1][2],
        ],
        [
            matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0],
            matrix[0][1] * matrix[2][0] - matrix[0][0] * matrix[2][1],
            matrix[0][0] * matrix[1][1] - matrix[0][1] * matrix[1][0],
        ],
    ];
    let inverse = inverse.map(|row| row.map(|value| value / determinant));
    inverse
        .iter()
        .flatten()
        .all(|value| value.is_finite())
        .then_some(inverse)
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

fn cached_face_normal(
    index: usize,
    triangles: &[[u32; 3]],
    vertices: &[Option<[f64; 3]>],
    normals: &mut [Option<[f64; 3]>],
    ready: &mut [bool],
) -> Option<[f64; 3]> {
    if *ready.get(index)? {
        return normals[index];
    }
    let [a, b, c] = *triangles.get(index)?;
    let (Some(a), Some(b), Some(c)) = (
        vertices.get(a as usize).copied().flatten(),
        vertices.get(b as usize).copied().flatten(),
        vertices.get(c as usize).copied().flatten(),
    ) else {
        ready[index] = true;
        return None;
    };
    let normal = face_normal(&[a, b, c]);
    ready[index] = true;
    if normal.iter().any(|value| *value != 0.0) {
        normals[index] = Some(normal);
    }
    normals[index]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn selected_tint(color: Color32) -> Color32 {
    let mix =
        |channel: u8, highlight: u8| ((u16::from(channel) * 2 + u16::from(highlight)) / 3) as u8;
    Color32::from_rgb(
        mix(color.r(), 255),
        mix(color.g(), 195),
        mix(color.b(), 86),
    )
}
