//! Reusable triangulated-surface representation for content-provided geometry.
use super::depth_surface::ApertureVolume;
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings};
use crate::ui::visualization::Dataset;
use eframe::egui::{self, Color32};
use usf_core::{AddressedPosition, LocalPosition};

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
    let camera_basis = crate::ui::viewport::camera_basis(context.view);

    for mesh in meshes {
        if !mesh.projection.visible {
            continue;
        }
        let origin = mesh
            .snapshot
            .local_bounds
            .map(|[minimum, maximum]| {
                std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5)
            })
            .unwrap_or([0.0; 3]);
        let Some(projection) = mesh.projection.around(origin) else {
            continue;
        };
        if !mesh_bounds_visible(mesh, projection, context.view, context.rect, &camera_basis) {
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
        let aperture = child_aperture(context, mesh, meshes);
        let aperture_bounds = aperture.map_or(context.rect, |aperture| {
            aperture_screen_bounds(mesh, aperture, context.view, context.rect, &camera_basis)
        });

        let projected_vertices = mesh
            .snapshot
            .vertices
            .iter()
            .map(|point| projection.point(*point))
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
        let mut face_normals = vec![None; mesh.snapshot.triangles.len()];
        let mut normal_ready = vec![false; mesh.snapshot.triangles.len()];

        for (triangle_index, [ia, ib, ic]) in mesh.snapshot.triangles.iter().copied().enumerate() {
            let [Some(screen_a), Some(screen_b), Some(screen_c)] =
                [ia, ib, ic].map(|index| screen_vertices.get(index as usize).copied().flatten())
            else {
                continue;
            };
            if !triangle_intersects_rect(screen_a, screen_b, screen_c, context.rect) {
                continue;
            }
            let (Some(a), Some(b), Some(c)) = (
                projected_vertices.get(ia as usize).copied().flatten(),
                projected_vertices.get(ib as usize).copied().flatten(),
                projected_vertices.get(ic as usize).copied().flatten(),
            ) else {
                continue;
            };
            let (Some(chart_a), Some(chart_b), Some(chart_c)) = (
                mesh.snapshot.vertices.get(ia as usize).copied(),
                mesh.snapshot.vertices.get(ib as usize).copied(),
                mesh.snapshot.vertices.get(ic as usize).copied(),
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
            context.surfaces.triangle(
                points,
                chart_points,
                colors,
                aperture.filter(|_| {
                    triangle_intersects_rect(screen_a, screen_b, screen_c, aperture_bounds)
                }),
            );
        }

        for edge_topology in mesh.topology.iter() {
            let [ia, ib] = edge_topology.vertices;
            let (Some(screen_start), Some(screen_end)) = (
                screen_vertices.get(ia as usize).copied().flatten(),
                screen_vertices.get(ib as usize).copied().flatten(),
            ) else {
                continue;
            };
            if !segment_intersects_rect(screen_start, screen_end, context.rect) {
                continue;
            }
            let (Some(start), Some(end), Some(chart_start), Some(chart_end)) = (
                projected_vertices.get(ia as usize).copied().flatten(),
                projected_vertices.get(ib as usize).copied().flatten(),
                mesh.snapshot.vertices.get(ia as usize).copied(),
                mesh.snapshot.vertices.get(ib as usize).copied(),
            ) else {
                continue;
            };
            let mut first_normal = None;
            let mut is_feature_edge = false;
            for triangle_index in edge_topology.adjacent_triangles.iter() {
                let Some(normal) = cached_face_normal(
                    *triangle_index as usize,
                    &mesh.snapshot.triangles,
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
                context.surfaces.edge(
                    start,
                    end,
                    chart_start,
                    chart_end,
                    edge,
                    if selected { 2.0 } else { 1.0 },
                    aperture.filter(|_| {
                        segment_intersects_rect(screen_start, screen_end, aperture_bounds)
                    }),
                );
            }
        }

        let show_label = !context.observation.is_composite()
            || context
                .observation
                .scale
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

fn mesh_bounds_visible(
    mesh: &crate::ui::visualization::SpatialGeometry,
    projection: crate::ui::visualization::RelativeProjection,
    view: &crate::ui::viewport::ViewState,
    rect: egui::Rect,
    basis: &crate::ui::viewport::CameraBasis,
) -> bool {
    let Some([minimum, maximum]) = mesh.snapshot.local_bounds else {
        return true;
    };
    let mut bounds = egui::Rect::NOTHING;
    for corner in 0..8 {
        let point = std::array::from_fn(|axis| {
            if corner & (1 << axis) == 0 {
                minimum[axis]
            } else {
                maximum[axis]
            }
        });
        let Some(screen) = projection.point(point).and_then(|point| {
            crate::ui::viewport::project_world_with_basis(point, view, rect, Some(basis))
        }) else {
            // A box crossing the camera plane can project across the whole
            // viewport; corner-only bounds are then not a safe culling test.
            return true;
        };
        bounds.extend_with(screen);
    }
    bounds.intersects(rect)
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

/// The aperture shader only needs to run for fragments whose projected
/// triangle can touch the aperture's screen footprint. Outside that footprint
/// no camera ray can cross the 3D volume, so the exact volumetric test is a
/// no-op and can be omitted for that primitive.
fn aperture_screen_bounds(
    mesh: &crate::ui::visualization::SpatialGeometry,
    aperture: ApertureVolume,
    view: &crate::ui::viewport::ViewState,
    rect: egui::Rect,
    basis: &crate::ui::viewport::CameraBasis,
) -> egui::Rect {
    let Some(local_to_world) = inverse_basis(aperture.world_to_local) else {
        return rect;
    };
    let mut bounds = egui::Rect::NOTHING;
    for corner in 0..8 {
        let local: [f64; 3] =
            std::array::from_fn(|axis| if corner & (1 << axis) == 0 { -1.0 } else { 1.0 });
        let point = std::array::from_fn(|row| {
            aperture.center[row]
                + (0..3)
                    .map(|column| local_to_world[row][column] * local[column])
                    .sum::<f64>()
        });
        let Some(screen) = mesh.projection.point(point).and_then(|point| {
            crate::ui::viewport::project_world_with_basis(point, view, rect, Some(basis))
        }) else {
            // A box crossing the camera plane needs a conservative full-rect
            // bound; corner-only projection would otherwise clip its footprint.
            return rect;
        };
        bounds.extend_with(screen);
    }
    bounds
}

/// A finer realization replaces its parent's 3D region when the view ray
/// crosses that region behind the parent surface. Coordinates stay in the
/// parent chart, so scale gaps never have to be resolved by mesh vertices.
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
    if child.snapshot.triangles.is_empty() {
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
    let parent_address = parent.snapshot.realization_address.as_ref()?;
    let mut focus = AddressedPosition::new(
        context.view.focus_address.clone(),
        LocalPosition::new(context.view.focus_point).ok()?,
    )
    .ok()?;
    focus
        .translate(std::array::from_fn(|axis| {
            context.view.position[axis] - context.view.focus_point[axis]
        }))
        .ok()?;
    let camera = focus.at_scale(parent_address.scale()).ok()?;
    if camera.address() != parent_address {
        return None;
    }

    let mut parent_half_axes = [[0.0; 3]; 3];
    for (column, parent_axis) in parent_half_axes.iter_mut().enumerate() {
        *parent_axis =
            std::array::from_fn(|row| region.basis[row][column] * region.half_extent[column]);
    }
    let axes =
        std::array::from_fn(|row| std::array::from_fn(|column| parent_half_axes[column][row]));
    let active_scale = context.view.focus_address.scale();
    let parent_forward = aperture_forward(context)
        .map(|value| value * active_scale.coordinate_factor_to(parent_address.scale()));
    let inverse = inverse_basis(axes)?;
    let forward = std::array::from_fn::<_, 3, _>(|row| {
        (0..3)
            .map(|column| inverse[row][column] * parent_forward[column])
            .sum::<f64>()
    });
    let forward_length = forward
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    if !forward_length.is_finite() || forward_length <= f64::EPSILON {
        return None;
    }
    Some(ApertureVolume {
        center: region.center,
        world_to_local: inverse,
        camera: camera.local().coordinates(),
        forward: forward.map(|value| value / forward_length),
    })
}

fn aperture_forward(context: &DrawContext<'_>) -> [f64; 3] {
    match context.view.mode {
        crate::ui::viewport::ViewMode::Perspective => {
            crate::ui::viewport::camera_basis(context.view).2
        }
        crate::ui::viewport::ViewMode::Xy => [0.0, 0.0, -1.0],
        crate::ui::viewport::ViewMode::Xz => [0.0, -1.0, 0.0],
        crate::ui::viewport::ViewMode::Yz => [-1.0, 0.0, 0.0],
    }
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
    Color32::from_rgba_unmultiplied(
        mix(color.r(), 255),
        mix(color.g(), 195),
        mix(color.b(), 86),
        color.a().max(145),
    )
}
