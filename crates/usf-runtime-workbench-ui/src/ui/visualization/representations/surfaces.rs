//! Reusable triangulated-surface representation for content-provided geometry.
use super::depth_surface::{ApertureVolume, CachedSurfacePart, SurfaceGeometry};
use super::{DrawContext, MethodDescriptor, MethodId, MethodSettings, ScaleTransition};
use crate::ui::visualization::Dataset;
use egui::{self, Color32};
use std::sync::Arc;

pub const DESCRIPTOR: MethodDescriptor = MethodDescriptor {
    id: MethodId::Surfaces,
    label: "Surfaces",
    accepts: super::super::DatasetKind::SpatialGeometry,
    defaults,
    draw,
    show_settings,
};

#[derive(Clone, Copy)]
struct SurfaceVertex {
    chart: [f64; 3],
    aperture_local: Option<[f64; 3]>,
    view: Option<[f64; 3]>,
    screen: Option<egui::Pos2>,
}

/// Synthetic CPU-only profile for the real surface-composition path.
#[doc(hidden)]
pub fn profile_composition(
    data: &crate::ui::visualization::VisualizationData,
    view: &crate::ui::viewport::ViewState,
    observation: &crate::runtime::ObservationContext,
    rect: egui::Rect,
    iterations: usize,
) -> Vec<(f64, usize, usize)> {
    let context = egui::Context::default();
    (0..iterations)
        .map(|_| {
            let mut result = None;
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                let painter = ui.painter().clone();
                let mut surfaces = super::depth_surface::SurfaceBatch::default();
                let mut points = Vec::new();
                let mut draw = super::DrawContext {
                    painter: &painter,
                    rect,
                    view,
                    scale_transition: super::ScaleTransition::from_view(view),
                    observation,
                    data,
                    selected: None,
                    selected_realization: None,
                    points: &mut points,
                    surfaces: &mut surfaces,
                };
                let started = std::time::Instant::now();
                let _ = self::draw(&mut draw, MethodSettings::Surfaces);
                drop(draw);
                result = Some((
                    started.elapsed().as_secs_f64() * 1_000.0,
                    surfaces.parts.iter().map(|part| part.triangles.len()).sum(),
                    surfaces.parts.iter().map(|part| part.edges.len()).sum(),
                ));
            });
            output.textures_delta.clear();
            result.expect("egui profile closure ran")
        })
        .collect()
}

/// Profile the default camera against a nested snapshot without exposing the
/// workbench's internal viewport module to example consumers.
#[doc(hidden)]
pub fn profile_nested_composition(
    data: &crate::ui::visualization::VisualizationData,
    observation: &crate::runtime::ObservationContext,
    rect: egui::Rect,
    iterations: usize,
) -> Vec<(f64, usize, usize)> {
    let mut view = crate::ui::viewport::ViewState::default();
    if let Some(addressed) = &observation.addressed_location {
        view.focus_address = addressed.address().clone();
        view.focus_point = addressed.local().coordinates();
    }
    profile_composition(data, &view, observation, rect, iterations)
}

/// Profile wheel-driven scale morphs against one retained egui cache.
/// Returns `(progress, changed_frame_ms, repeated_frame_ms)` for each step.
#[doc(hidden)]
pub fn profile_transition_composition(
    data: &crate::ui::visualization::VisualizationData,
    observation: &crate::runtime::ObservationContext,
    rect: egui::Rect,
    parent_scale: usf_core::Scale,
    steps: usize,
) -> Vec<(f64, f64, f64)> {
    let context = egui::Context::default();
    let mut view = crate::ui::viewport::ViewState::default();
    if let Some(addressed) = &observation.addressed_location {
        if let Ok(at_scale) = addressed.at_scale(parent_scale) {
            view.focus_address = at_scale.address().clone();
            view.focus_point = at_scale.local().coordinates();
        }
    }
    let steps = steps.max(2);
    let mut samples = Vec::with_capacity(steps);
    for step in 0..steps {
        view.scale_zoom_log10 = step as f64 / (steps - 1) as f64;
        let progress = ScaleTransition::from_view(&view).progress_from_parent(parent_scale);
        let draw_once = || {
            let mut result = None;
            let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                let painter = ui.painter().clone();
                let mut surfaces = super::depth_surface::SurfaceBatch::default();
                let mut points = Vec::new();
                let mut draw = super::DrawContext {
                    painter: &painter,
                    rect,
                    view: &view,
                    scale_transition: ScaleTransition::from_view(&view),
                    observation,
                    data,
                    selected: None,
                    selected_realization: None,
                    points: &mut points,
                    surfaces: &mut surfaces,
                };
                let started = std::time::Instant::now();
                let _ = self::draw(&mut draw, MethodSettings::Surfaces);
                result = Some(started.elapsed().as_secs_f64() * 1_000.0);
            });
            output.textures_delta.clear();
            result.expect("egui profile closure ran")
        };
        let changed = draw_once();
        let repeated = draw_once();
        samples.push((progress, changed, repeated));
    }
    samples
}

fn defaults() -> MethodSettings {
    MethodSettings::Surfaces
}

fn show_settings(_: &mut egui::Ui, _: &mut MethodSettings) {}

fn draw(context: &mut DrawContext<'_>, _: MethodSettings) -> Result<(), String> {
    #[cfg(feature = "profiling-tracy")]
    let _span = bevy::log::info_span!(
        "usf.presentation.surface_composition",
        scale = ?context.observation.scale,
        meshes = match &context.data.data {
            Dataset::SpatialGeometry(meshes) => meshes.len(),
            _ => 0,
        },
    )
    .entered();
    let started = std::time::Instant::now();
    let Dataset::SpatialGeometry(meshes) = &context.data.data else {
        return Err("Surfaces expects spatial geometry".into());
    };
    let input_triangles = meshes
        .iter()
        .map(|mesh| mesh.snapshot.triangles.len())
        .sum::<usize>();
    let input_edges = meshes.iter().map(|mesh| mesh.topology.len()).sum::<usize>();
    let initial_triangles = context
        .surfaces
        .parts
        .iter()
        .map(|part| part.triangles.len())
        .sum::<usize>();
    let initial_edges = context
        .surfaces
        .parts
        .iter()
        .map(|part| part.edges.len())
        .sum::<usize>();
    let cache_id = egui::Id::new("usf.surface_geometry_cache");
    let mut cache = context.painter.ctx().data(|data| {
        data.get_temp::<super::depth_surface::SurfaceGeometryCache>(cache_id)
            .unwrap_or_default()
    });
    let camera_basis = crate::ui::viewport::camera_basis(context.view);
    let profile_bypass_aperture = std::env::var_os("USF_PROFILE_BYPASS_APERTURE").is_some();

    for mesh in meshes {
        #[cfg(feature = "profiling-tracy")]
        let _mesh_span = bevy::log::info_span!(
            "usf.presentation.surface_mesh",
            scale = mesh.snapshot.scale.as_str(),
            triangles = mesh.snapshot.triangles.len(),
            transition_strip = mesh.transition_strip,
        )
        .entered();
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
        let strip_is_renderable = mesh
            .snapshot
            .child_transition_strip
            .as_ref()
            .is_some_and(|strip| !strip.triangles.is_empty() && !strip.target_vertices.is_empty());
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
        let morph = mesh
            .snapshot
            .parent_morph
            .as_ref()
            .filter(|morph| morph.source_vertices.len() == morph.target_vertices.len());
        let presentation_triangles = morph
            .map(|morph| morph.triangles.as_ref())
            .unwrap_or(mesh.snapshot.triangles.as_ref());
        let progress_key = morph.map(|morph| {
            context
                .scale_transition
                .progress_from_parent(morph.parent_scale)
                .to_bits()
        });
        let show_label = !context.observation.is_composite()
            || context
                .observation
                .scale
                .specific()
                .is_none_or(|scale| mesh.snapshot.scale == scale);
        let cached_index = cache.parts.iter().position(|cached| {
            cached.source.snapshot.phenomenon_id == mesh.snapshot.phenomenon_id
                && cached.source.snapshot.realization_id == mesh.snapshot.realization_id
                && cached.source.snapshot.scale == mesh.snapshot.scale
                && cached.source.transition_strip == mesh.transition_strip
        });
        if let Some(index) = cached_index {
            let cached = &cache.parts[index];
            if same_spatial_geometry_source(&cached.source, mesh)
                && cached.aperture == aperture
                && cached.progress == progress_key
                && cached.selected == selected
                && cached.label == (show_label && !mesh.transition_strip)
                && cached.bypass_aperture == profile_bypass_aperture
            {
                context.surfaces.parts.push(Arc::clone(&cached.geometry));
                continue;
            }
        }
        let mut part = SurfaceGeometry::default();
        let mut submitted_triangles = 0;
        #[cfg(feature = "profiling-tracy")]
        let _projection_span = bevy::log::info_span!(
            "usf.presentation.surface_mesh.vertex_projection",
            vertices = morph.map_or(mesh.snapshot.vertices.len(), |morph| {
                morph.source_vertices.len()
            }),
            morphed = morph.is_some(),
        )
        .entered();
        let vertex_count = morph.map_or(mesh.snapshot.vertices.len(), |morph| {
            morph.source_vertices.len()
        });
        let progress = progress_key.map(f64::from_bits);
        let mut vertices = Vec::with_capacity(vertex_count);
        for index in 0..vertex_count {
            let chart = if let (Some(morph), Some(progress)) = (morph, progress) {
                let source = morph.source_vertices[index];
                let target = morph.target_vertices[index];
                std::array::from_fn(|axis| source[axis] + (target[axis] - source[axis]) * progress)
            } else {
                mesh.snapshot.vertices[index]
            };
            let view = mesh.projection.point(chart);
            let screen = view.and_then(|point| {
                crate::ui::viewport::project_world_with_basis(
                    point,
                    context.view,
                    context.rect,
                    Some(&camera_basis),
                )
            });
            vertices.push(SurfaceVertex {
                chart,
                aperture_local: aperture.map(|aperture| aperture_local(chart, aperture)),
                view,
                screen,
            });
        }
        let mut face_normals = vec![None; presentation_triangles.len()];
        let mut normal_ready = vec![false; presentation_triangles.len()];
        #[cfg(feature = "profiling-tracy")]
        drop(_projection_span);

        #[cfg(feature = "profiling-tracy")]
        let _triangle_span = bevy::log::info_span!(
            "usf.presentation.surface_mesh.triangles",
            triangles = presentation_triangles.len(),
            aperture_clip = aperture.is_some() && !profile_bypass_aperture,
        )
        .entered();
        for (triangle_index, [ia, ib, ic]) in presentation_triangles.iter().copied().enumerate() {
            let (Some(a_vertex), Some(b_vertex), Some(c_vertex)) = (
                vertices.get(ia as usize).copied(),
                vertices.get(ib as usize).copied(),
                vertices.get(ic as usize).copied(),
            ) else {
                continue;
            };
            if let [Some(screen_a), Some(screen_b), Some(screen_c)] =
                [a_vertex.screen, b_vertex.screen, c_vertex.screen]
            {
                if !triangle_intersects_rect(screen_a, screen_b, screen_c, context.rect) {
                    continue;
                }
            }
            let (Some(a), Some(b), Some(c)) = (a_vertex.view, b_vertex.view, c_vertex.view) else {
                continue;
            };
            let points = [a, b, c];
            let chart_points = [a_vertex.chart, b_vertex.chart, c_vertex.chart];
            let aperture_local_points = aperture.and_then(|_| {
                Some([
                    a_vertex.aperture_local?,
                    b_vertex.aperture_local?,
                    c_vertex.aperture_local?,
                ])
            });
            let aperture_relation = aperture_local_points.map(classify_aperture_points);
            if aperture_relation == Some(ApertureRelation::Inside) {
                continue;
            }
            let area_squared = face_area_squared(&points);
            if !area_squared.is_finite() || area_squared <= f64::EPSILON * f64::EPSILON {
                normal_ready[triangle_index] = true;
                continue;
            }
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
            if aperture.is_some() {
                if profile_bypass_aperture {
                    part.triangle(points, colors);
                    submitted_triangles += 1;
                } else {
                    match aperture_relation {
                        Some(ApertureRelation::Outside) => {
                            part.triangle(points, colors);
                            submitted_triangles += 1;
                        }
                        Some(ApertureRelation::Intersects) => {
                            submitted_triangles += visit_triangle_fragments(
                                chart_points,
                                aperture_local_points.expect("aperture points were classified"),
                                points,
                                colors,
                                |fragment| {
                                    part.triangle(
                                        fragment.map(|vertex| vertex.view),
                                        fragment.map(|vertex| vertex.color),
                                    );
                                },
                            );
                        }
                        Some(ApertureRelation::Inside) => {
                            unreachable!("inside triangles returned above")
                        }
                        None => unreachable!("aperture relation exists when aperture exists"),
                    }
                }
            } else {
                part.triangle(points, colors);
                submitted_triangles += 1;
            }
        }
        #[cfg(feature = "profiling-tracy")]
        drop(_triangle_span);

        #[cfg(feature = "profiling-tracy")]
        let _edge_span = bevy::log::info_span!(
            "usf.presentation.surface_mesh.edges",
            edges = mesh.topology.len(),
            aperture_clip = aperture.is_some() && !profile_bypass_aperture,
        )
        .entered();
        for edge_topology in mesh.topology.iter() {
            let [ia, ib] = edge_topology.vertices;
            let (Some(start_vertex), Some(end_vertex)) = (
                vertices.get(ia as usize).copied(),
                vertices.get(ib as usize).copied(),
            ) else {
                continue;
            };
            if let (Some(screen_start), Some(screen_end)) = (start_vertex.screen, end_vertex.screen)
            {
                if !segment_intersects_rect(screen_start, screen_end, context.rect) {
                    continue;
                }
            }
            let (Some(start), Some(end)) = (start_vertex.view, end_vertex.view) else {
                continue;
            };
            let (chart_start, chart_end) = (start_vertex.chart, end_vertex.chart);
            let segment_aperture_local = aperture
                .and_then(|_| Some([start_vertex.aperture_local?, end_vertex.aperture_local?]));
            let segment_aperture_relation = segment_aperture_local
                .filter(|_| !profile_bypass_aperture)
                .map(classify_aperture_points);
            if segment_aperture_relation == Some(ApertureRelation::Inside) {
                continue;
            }
            let mut first_normal = None;
            let mut is_feature_edge = false;
            for triangle_index in edge_topology.adjacent_triangles.iter() {
                let Some(normal) = cached_face_normal(
                    *triangle_index as usize,
                    presentation_triangles,
                    &vertices,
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
                if aperture.is_some() {
                    if profile_bypass_aperture {
                        part.edge(start, end, edge, if selected { 2.0 } else { 1.0 });
                    } else if segment_aperture_relation == Some(ApertureRelation::Outside) {
                        part.edge(start, end, edge, if selected { 2.0 } else { 1.0 });
                    } else {
                        visit_segment_fragments(
                            ApertureVertex {
                                chart: chart_start,
                                local: start_vertex.aperture_local.expect("aperture endpoint"),
                                view: start,
                                color: Color32::WHITE,
                            },
                            ApertureVertex {
                                chart: chart_end,
                                local: end_vertex.aperture_local.expect("aperture endpoint"),
                                view: end,
                                color: Color32::WHITE,
                            },
                            |fragment_start, fragment_end| {
                                part.edge(
                                    fragment_start.view,
                                    fragment_end.view,
                                    edge,
                                    if selected { 2.0 } else { 1.0 },
                                );
                            },
                        );
                    }
                } else {
                    part.edge(start, end, edge, if selected { 2.0 } else { 1.0 });
                }
            }
        }
        #[cfg(feature = "profiling-tracy")]
        drop(_edge_span);

        #[cfg(feature = "profiling-tracy")]
        let _diagnostics_span = bevy::log::info_span!(
            "usf.presentation.surface_mesh.labels_diagnostics",
            vertices = mesh.snapshot.vertices.len(),
        )
        .entered();
        if show_label && !mesh.transition_strip && !mesh.snapshot.vertices.is_empty() {
            let center = vertices.iter().fold([0.0; 3], |mut sum, vertex| {
                for axis in 0..3 {
                    sum[axis] += vertex.chart[axis] / vertices.len() as f64;
                }
                sum
            });
            if let Some(center) = mesh.projection.point(center) {
                part.label(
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
        part.diagnostics.push(format!(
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
        let part = Arc::new(part);
        context.surfaces.parts.push(Arc::clone(&part));
        let entry = CachedSurfacePart {
            source: mesh.clone(),
            aperture,
            progress: progress_key,
            selected,
            label: show_label && !mesh.transition_strip,
            bypass_aperture: profile_bypass_aperture,
            geometry: part,
        };
        if let Some(index) = cached_index {
            cache.parts[index] = entry;
        } else {
            cache.parts.push(entry);
        }
        #[cfg(feature = "profiling-tracy")]
        drop(_diagnostics_span);
    }
    let submitted_triangles = context
        .surfaces
        .parts
        .iter()
        .map(|part| part.triangles.len())
        .sum::<usize>();
    let submitted_edges = context
        .surfaces
        .parts
        .iter()
        .map(|part| part.edges.len())
        .sum::<usize>();
    let diagnostics = format!(
        "Surface composition: {:.2} ms, {} models, {} source triangles, {} source edges, {} submitted triangles, {} submitted edges",
        started.elapsed().as_secs_f64() * 1_000.0,
        meshes.len(),
        input_triangles,
        input_edges,
        submitted_triangles.saturating_sub(initial_triangles),
        submitted_edges.saturating_sub(initial_edges),
    );
    context.surfaces.diagnostics.push(diagnostics);
    cache.parts.truncate(meshes.len().saturating_mul(2).max(96));
    context
        .painter
        .ctx()
        .data_mut(|data| data.insert_temp(cache_id, cache));
    Ok(())
}

fn same_spatial_geometry_source(
    left: &crate::ui::visualization::SpatialGeometry,
    right: &crate::ui::visualization::SpatialGeometry,
) -> bool {
    let left_snapshot = &left.snapshot;
    let right_snapshot = &right.snapshot;
    left_snapshot.phenomenon_id == right_snapshot.phenomenon_id
        && left_snapshot.realization_id == right_snapshot.realization_id
        && left_snapshot.realization_address == right_snapshot.realization_address
        && left_snapshot.scale == right_snapshot.scale
        && left_snapshot.name == right_snapshot.name
        && left_snapshot.local_bounds == right_snapshot.local_bounds
        && left_snapshot.sampling_divisions == right_snapshot.sampling_divisions
        && Arc::ptr_eq(&left_snapshot.vertices, &right_snapshot.vertices)
        && Arc::ptr_eq(&left_snapshot.triangles, &right_snapshot.triangles)
        && Arc::ptr_eq(&left_snapshot.vertex_colors, &right_snapshot.vertex_colors)
        && same_morph_source(&left_snapshot.parent_morph, &right_snapshot.parent_morph)
        && same_morph_source(
            &left_snapshot.child_transition_strip,
            &right_snapshot.child_transition_strip,
        )
        && Arc::ptr_eq(&left.topology, &right.topology)
        && left.projection == right.projection
        && left.child_region == right.child_region
        && left.transition_strip == right.transition_strip
}

fn same_morph_source(
    left: &Option<usf_core::runtime::SurfaceMeshMorphSnapshot>,
    right: &Option<usf_core::runtime::SurfaceMeshMorphSnapshot>,
) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            left.parent_scale == right.parent_scale
                && left.replacement_bounds == right.replacement_bounds
                && Arc::ptr_eq(&left.source_vertices, &right.source_vertices)
                && Arc::ptr_eq(&left.target_vertices, &right.target_vertices)
                && Arc::ptr_eq(&left.triangles, &right.triangles)
        }
        _ => false,
    }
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
            [
                dot(relative, basis.0),
                dot(relative, basis.1),
                dot(relative, basis.2),
            ]
        })
        .collect::<Vec<_>>();
    if outside_camera_frustum(&camera_corners, view, rect) {
        return false;
    }

    let mut bounds = egui::Rect::NOTHING;
    for point in projected_corners {
        let Some(screen) =
            crate::ui::viewport::project_world_with_basis(point, view, rect, Some(basis))
        else {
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
            plane[0] * point[0] + plane[1] * point[1] + plane[2] * point[2] + plane[3] < 0.0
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
    local: [f64; 3],
    view: [f64; 3],
    color: Color32,
}

impl Default for ApertureVertex {
    fn default() -> Self {
        Self {
            chart: [0.0; 3],
            local: [0.0; 3],
            view: [0.0; 3],
            color: Color32::TRANSPARENT,
        }
    }
}

/// A triangle clipped by the six aperture half-spaces has at most nine
/// vertices: each plane can add at most one to the original three.
const APERTURE_POLYGON_CAPACITY: usize = 9;

#[derive(Clone, Copy)]
struct AperturePolygon {
    vertices: [ApertureVertex; APERTURE_POLYGON_CAPACITY],
    len: usize,
}

impl AperturePolygon {
    fn empty() -> Self {
        Self {
            vertices: [ApertureVertex::default(); APERTURE_POLYGON_CAPACITY],
            len: 0,
        }
    }

    fn push(&mut self, vertex: ApertureVertex) {
        assert!(
            self.len < APERTURE_POLYGON_CAPACITY,
            "aperture clipping exceeded the triangle polygon bound"
        );
        self.vertices[self.len] = vertex;
        self.len += 1;
    }

    fn iter(&self) -> impl Iterator<Item = &ApertureVertex> {
        self.vertices[..self.len].iter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ApertureRelation {
    /// The point set's aperture-local AABB is disjoint from the aperture.
    Outside,
    /// The point set's aperture-local AABB is wholly inside the aperture.
    Inside,
    /// Bounds overlap the aperture boundary and exact clipping is required.
    Intersects,
}

fn classify_aperture_points<const N: usize>(local_points: [[f64; 3]; N]) -> ApertureRelation {
    let mut wholly_inside = true;
    for axis in 0..3 {
        let mut minimum = local_points[0][axis];
        let mut maximum = minimum;
        for point in local_points.iter().skip(1) {
            minimum = minimum.min(point[axis]);
            maximum = maximum.max(point[axis]);
        }
        if maximum < -1.0 || minimum > 1.0 {
            return ApertureRelation::Outside;
        }
        wholly_inside &= minimum >= -1.0 && maximum <= 1.0;
    }
    if wholly_inside {
        ApertureRelation::Inside
    } else {
        ApertureRelation::Intersects
    }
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
    polygon: &AperturePolygon,
    axis: usize,
    boundary: f64,
    keep_greater: bool,
) -> AperturePolygon {
    if polygon.len == 0 {
        return AperturePolygon::empty();
    }
    let coordinate = |vertex: ApertureVertex| vertex.local[axis];
    let inside = |vertex: ApertureVertex| {
        let value = coordinate(vertex);
        if keep_greater {
            value >= boundary
        } else {
            value <= boundary
        }
    };
    let mut output = AperturePolygon::empty();
    let mut previous = polygon.vertices[polygon.len - 1];
    let mut previous_inside = inside(previous);
    for current in polygon.iter().copied() {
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
    let channel =
        |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * fraction).round() as u8;
    ApertureVertex {
        chart: point(first.chart, second.chart),
        local: point(first.local, second.local),
        view: point(first.view, second.view),
        color: Color32::from_rgba_unmultiplied(
            channel(first.color.r(), second.color.r()),
            channel(first.color.g(), second.color.g()),
            channel(first.color.b(), second.color.b()),
            channel(first.color.a(), second.color.a()),
        ),
    }
}

fn visit_triangle_fragments(
    chart: [[f64; 3]; 3],
    local: [[f64; 3]; 3],
    view: [[f64; 3]; 3],
    colors: [Color32; 3],
    mut visit_triangle: impl FnMut([ApertureVertex; 3]),
) -> usize {
    let mut inside = AperturePolygon::empty();
    for index in 0..3 {
        inside.push(ApertureVertex {
            chart: chart[index],
            local: local[index],
            view: view[index],
            color: colors[index],
        });
    }
    let mut triangle_count = 0;
    for axis in 0..3 {
        let low_outside = clip_aperture_polygon(&inside, axis, -1.0, false);
        triangle_count += visit_polygon_triangles(&low_outside, &mut visit_triangle);
        inside = clip_aperture_polygon(&inside, axis, -1.0, true);

        let high_outside = clip_aperture_polygon(&inside, axis, 1.0, true);
        triangle_count += visit_polygon_triangles(&high_outside, &mut visit_triangle);
        inside = clip_aperture_polygon(&inside, axis, 1.0, false);
    }
    triangle_count
}

fn visit_polygon_triangles(
    polygon: &AperturePolygon,
    visit_triangle: &mut impl FnMut([ApertureVertex; 3]),
) -> usize {
    if polygon.len < 3 {
        return 0;
    }
    for index in 1..polygon.len - 1 {
        visit_triangle([
            polygon.vertices[0],
            polygon.vertices[index],
            polygon.vertices[index + 1],
        ]);
    }
    polygon.len - 2
}

fn partition_segment(
    start: ApertureVertex,
    end: ApertureVertex,
    axis: usize,
    boundary: f64,
    inside_greater: bool,
) -> (
    Option<(ApertureVertex, ApertureVertex)>,
    Option<(ApertureVertex, ApertureVertex)>,
) {
    let start_value = start.local[axis];
    let end_value = end.local[axis];
    let inside = |value: f64| {
        if inside_greater {
            value >= boundary
        } else {
            value <= boundary
        }
    };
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

fn visit_segment_fragments(
    start: ApertureVertex,
    end: ApertureVertex,
    mut visit_segment: impl FnMut(ApertureVertex, ApertureVertex),
) -> usize {
    let mut remaining = Some((start, end));
    let mut fragment_count = 0;
    for axis in 0..3 {
        for (boundary, inside_greater) in [(-1.0, true), (1.0, false)] {
            let Some((start, end)) = remaining else { break };
            let (inside, outside) = partition_segment(start, end, axis, boundary, inside_greater);
            if let Some(outside) = outside {
                visit_segment(outside.0, outside.1);
                fragment_count += 1;
            }
            remaining = inside;
        }
    }
    fragment_count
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
    let normal = face_cross(triangle);
    let length = dot(normal, normal).sqrt();
    if length.is_finite() && length > f64::EPSILON {
        normal.map(|value| value / length)
    } else {
        [0.0; 3]
    }
}

fn face_area_squared(triangle: &[[f64; 3]; 3]) -> f64 {
    let cross = face_cross(triangle);
    dot(cross, cross)
}

fn face_cross(triangle: &[[f64; 3]; 3]) -> [f64; 3] {
    let first: [f64; 3] = std::array::from_fn(|axis| triangle[1][axis] - triangle[0][axis]);
    let second: [f64; 3] = std::array::from_fn(|axis| triangle[2][axis] - triangle[0][axis]);
    [
        first[1] * second[2] - first[2] * second[1],
        first[2] * second[0] - first[0] * second[2],
        first[0] * second[1] - first[1] * second[0],
    ]
}

fn cached_face_normal(
    index: usize,
    triangles: &[[u32; 3]],
    vertices: &[SurfaceVertex],
    normals: &mut [Option<[f64; 3]>],
    ready: &mut [bool],
) -> Option<[f64; 3]> {
    if *ready.get(index)? {
        return normals[index];
    }
    let [a, b, c] = *triangles.get(index)?;
    let (Some(a), Some(b), Some(c)) = (
        vertices.get(a as usize)?.view,
        vertices.get(b as usize)?.view,
        vertices.get(c as usize)?.view,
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
