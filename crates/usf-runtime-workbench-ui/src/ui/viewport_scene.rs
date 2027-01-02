use super::runtime::WorkbenchApp;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{CameraOutputMode, Viewport, visibility::RenderLayers};
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use bevy_egui::{EguiContexts, PrimaryEguiContext};
use egui;

const MAX_CAMERA_POLYGON_POINTS: usize = 12;

#[derive(Component)]
pub(super) struct WorkbenchSceneCamera;

#[derive(Resource)]
pub(super) struct SceneMeshHandles {
    fill: Option<(Entity, Handle<Mesh>)>,
    edges: Option<(Entity, Handle<Mesh>)>,
    fill_material: Handle<StandardMaterial>,
    edge_material: Handle<StandardMaterial>,
    last_submission:
        Option<crate::ui::visualization::representations::depth_surface::SurfaceSubmission>,
}

pub(super) fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let fill_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Opaque,
        unlit: true,
        cull_mode: Some(bevy::render::render_resource::Face::Back),
        ..default()
    });
    let edge_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(SceneMeshHandles {
        fill: None,
        edges: None,
        fill_material: fill_material.clone(),
        edge_material: edge_material.clone(),
        last_submission: None,
    });
    commands.spawn((
        WorkbenchSceneCamera,
        Camera3d::default(),
        Msaa::Off,
        bevy::core_pipeline::oit::OrderIndependentTransparencySettings::default(),
        Camera {
            order: 0,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.075, 0.098, 0.133)),
            ..default()
        },
        Transform::default(),
        RenderLayers::layer(0),
    ));
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(bevy::render::render_resource::BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));
}

fn empty_mesh(topology: PrimitiveTopology) -> Mesh {
    Mesh::new(
        topology,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

pub(super) fn draw(
    mut commands: Commands,
    mut contexts: EguiContexts,
    mut workbench: NonSendMut<WorkbenchApp>,
    scene_camera: Single<
        (&mut Camera, &mut Transform, &mut Projection),
        With<WorkbenchSceneCamera>,
    >,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut handles: ResMut<SceneMeshHandles>,
    mut meshes: ResMut<Assets<Mesh>>,
) -> Result {
    let frame_started = std::time::Instant::now();
    let ctx = contexts.ctx_mut()?;
    ctx.data_mut(|data| {
        data.remove::<crate::ui::visualization::representations::depth_surface::SurfaceSubmission>(
            egui::Id::new("usf.bevy_surface_submission"),
        )
    });
    let mut root = egui::Ui::new(
        ctx.clone(),
        egui::Id::new("usf_workbench_root"),
        egui::UiBuilder::new().max_rect(ctx.viewport_rect()),
    );
    workbench.draw_ui(&mut root);
    let workbench_draw_ms = frame_started.elapsed().as_secs_f64() * 1_000.0;
    let submission = crate::ui::visualization::representations::depth_surface::take_submission(ctx);
    let (mut camera, mut transform, mut projection) = scene_camera.into_inner();
    let Some(submission) = submission else {
        crate::ui::visualization::representations::depth_surface::set_frame_diagnostic(
            ctx,
            format!("Workbench UI: {workbench_draw_ms:.2} ms; no scene submission"),
        );
        camera.is_active = false;
        handles.last_submission = None;
        set_mesh_visibility(&mut commands, handles.fill.as_ref(), Visibility::Hidden);
        set_mesh_visibility(&mut commands, handles.edges.as_ref(), Visibility::Hidden);
        return Ok(());
    };

    camera.is_active = true;
    let scale = window.scale_factor() as f32;
    let rect = submission.rect;
    camera.viewport = Some(Viewport {
        physical_position: UVec2::new(
            (rect.min.x * scale).max(0.0) as u32,
            (rect.min.y * scale).max(0.0) as u32,
        ),
        physical_size: UVec2::new(
            (rect.width() * scale).max(1.0) as u32,
            (rect.height() * scale).max(1.0) as u32,
        ),
        ..default()
    });
    // Surface vertices are converted into camera-relative coordinates before
    // they reach the GPU. Keep the Bevy camera at the origin looking down -Z;
    // sending chart positions through a world-space f32 transform would
    // reintroduce precision loss that the egui grid does not have.
    *transform = Transform::IDENTITY;
    *projection = match submission.view.mode {
        crate::ui::viewport::ViewMode::Perspective => {
            let near = crate::ui::viewport::camera_near_clip_distance(&submission.view) as f32;
            Projection::Perspective(PerspectiveProjection {
                fov: crate::ui::viewport::vertical_fov_radians(&submission.view) as f32,
                near,
                far: 1.0e6,
                near_clip_plane: Vec4::new(0.0, 0.0, -1.0, -near),
                ..default()
            })
        }
        _ => Projection::Orthographic(OrthographicProjection {
            near: crate::ui::viewport::camera_near_clip_distance(&submission.view) as f32,
            far: 1.0e6,
            scaling_mode: bevy::camera::ScalingMode::FixedVertical {
                viewport_height: (submission.view.effective_view_range() * 2.0) as f32,
            },
            ..OrthographicProjection::default_3d()
        }),
    };

    let unchanged = handles
        .last_submission
        .as_ref()
        .is_some_and(|previous| same_scene(previous, &submission));
    let (mesh_build_ms, scene_update_ms) = if unchanged {
        (0.0, 0.0)
    } else {
        let mesh_build_started = std::time::Instant::now();
        let (fill_mesh, edge_mesh) =
            meshes_from_submission(&submission.batch, &submission.view, rect);
        let mesh_build_ms = mesh_build_started.elapsed().as_secs_f64() * 1_000.0;
        let scene_update_started = std::time::Instant::now();
        let fill_material = handles.fill_material.clone();
        let edge_material = handles.edge_material.clone();
        update_mesh(
            &mut commands,
            &mut meshes,
            &mut handles.fill,
            fill_mesh,
            fill_material,
        );
        update_mesh(
            &mut commands,
            &mut meshes,
            &mut handles.edges,
            edge_mesh,
            edge_material,
        );
        let scene_update_ms = scene_update_started.elapsed().as_secs_f64() * 1_000.0;
        (mesh_build_ms, scene_update_ms)
    };
    crate::ui::visualization::representations::depth_surface::set_frame_diagnostic(
        ctx,
        format!(
            "Frame CPU: UI+composition {workbench_draw_ms:.2} ms; Bevy mesh build {mesh_build_ms:.2} ms; asset update {scene_update_ms:.2} ms; scales S{} ({:.3}), boom {:.3} base / {:.3} effective; scene {} triangles, {} edges",
            submission.view.focus_address.scale().exponent(),
            submission.view.scale_zoom_log10,
            submission.view.boom_length,
            submission.view.effective_boom_length(),
            submission.batch.triangles.len(),
            submission.batch.edges.len(),
        ),
    );
    if !unchanged {
        handles.last_submission = Some(submission);
    }
    Ok(())
}

fn same_scene(
    previous: &crate::ui::visualization::representations::depth_surface::SurfaceSubmission,
    current: &crate::ui::visualization::representations::depth_surface::SurfaceSubmission,
) -> bool {
    previous.rect == current.rect
        && previous.view == current.view
        && (std::sync::Arc::ptr_eq(&previous.batch, &current.batch)
            || (previous.batch.triangles == current.batch.triangles
                && previous.batch.edges == current.batch.edges
                && previous.batch.labels == current.batch.labels))
}

fn set_mesh_visibility(
    commands: &mut Commands,
    mesh: Option<&(Entity, Handle<Mesh>)>,
    visibility: Visibility,
) {
    if let Some((entity, _)) = mesh {
        commands.entity(*entity).insert(visibility);
    }
}

fn update_mesh(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    current: &mut Option<(Entity, Handle<Mesh>)>,
    next: Option<Mesh>,
    material: Handle<StandardMaterial>,
) {
    match (current.as_ref(), next) {
        (Some((entity, handle)), Some(next)) => {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                *mesh = next;
            }
            commands.entity(*entity).insert(Visibility::Visible);
        }
        (None, Some(next)) => {
            let handle = meshes.add(next);
            let entity = commands
                .spawn((
                    Mesh3d(handle.clone()),
                    MeshMaterial3d(material),
                    Transform::default(),
                    RenderLayers::layer(0),
                ))
                .id();
            *current = Some((entity, handle));
        }
        (Some((entity, _)), None) => {
            commands.entity(*entity).insert(Visibility::Hidden);
        }
        (None, None) => {}
    }
}

fn meshes_from_submission(
    batch: &crate::ui::visualization::representations::depth_surface::SurfaceBatch,
    view: &crate::ui::viewport::ViewState,
    rect: egui::Rect,
) -> (Option<Mesh>, Option<Mesh>) {
    let mut positions = Vec::<[f32; 3]>::with_capacity(batch.triangles.len() * 3);
    let mut colors = Vec::<[f32; 4]>::with_capacity(batch.triangles.len() * 3);
    let basis = crate::ui::viewport::view_basis(view);
    let planes = camera_frustum_planes(view, rect);
    for triangle in &batch.triangles {
        let mut polygon = [CameraVertex::default(); MAX_CAMERA_POLYGON_POINTS];
        let mut clipped = [CameraVertex::default(); MAX_CAMERA_POLYGON_POINTS];
        for index in 0..3 {
            polygon[index] = CameraVertex {
                position: to_camera_space(triangle.points[index], view.position, basis),
                color: triangle.colors[index].to_normalized_gamma_f32(),
            };
        }
        let mut polygon_len = 3;
        if polygon[..polygon_len].iter().any(|vertex| {
            !vertex
                .position
                .iter()
                .all(|coordinate| coordinate.is_finite())
        }) {
            continue;
        }
        for plane in planes {
            polygon_len = clip_polygon(&polygon[..polygon_len], plane, &mut clipped);
            std::mem::swap(&mut polygon, &mut clipped);
            if polygon_len < 3 {
                break;
            }
        }
        for index in 1..polygon_len.saturating_sub(1) {
            let vertices = [polygon[0], polygon[index], polygon[index + 1]];
            let [Some(a), Some(b), Some(c)] =
                vertices.map(|vertex| to_gpu_position(vertex.position))
            else {
                continue;
            };
            positions.extend([a, b, c]);
            colors.extend(vertices.map(|vertex| vertex.color));
        }
    }
    let fill = (!positions.is_empty()).then(|| {
        let mut mesh = empty_mesh(PrimitiveTopology::TriangleList);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh
    });

    let mut positions = Vec::<[f32; 3]>::with_capacity(batch.edges.len() * 2);
    let mut colors = Vec::<[f32; 4]>::with_capacity(batch.edges.len() * 2);
    for edge in &batch.edges {
        let start = CameraVertex {
            position: to_camera_space(edge.start, view.position, basis),
            color: edge.color.to_normalized_gamma_f32(),
        };
        let end = CameraVertex {
            position: to_camera_space(edge.end, view.position, basis),
            color: edge.color.to_normalized_gamma_f32(),
        };
        let Some((start, end)) = clip_segment(start, end, &planes) else {
            continue;
        };
        let (Some(start_position), Some(end_position)) = (
            to_gpu_position(start.position),
            to_gpu_position(end.position),
        ) else {
            continue;
        };
        positions.extend([start_position, end_position]);
        colors.extend([start.color, end.color]);
    }
    let edges = (!positions.is_empty()).then(|| {
        let mut mesh = empty_mesh(PrimitiveTopology::LineList);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh
    });
    (fill, edges)
}

#[derive(Clone, Copy, Default)]
struct CameraVertex {
    /// Camera-relative coordinates: right, up, forward depth.
    position: [f64; 3],
    color: [f32; 4],
}

fn camera_frustum_planes(view: &crate::ui::viewport::ViewState, rect: egui::Rect) -> [[f64; 4]; 6] {
    const FAR: f64 = 1.0e6;
    let near = crate::ui::viewport::camera_near_clip_distance(view);
    let aspect = f64::from(rect.width() / rect.height().max(1.0));
    match view.mode {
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
            let half_height = view.effective_view_range().clamp(1.0e-3, 1.0e6);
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
    }
}

fn to_camera_space(
    point: [f64; 3],
    camera: [f64; 3],
    basis: crate::ui::viewport::CameraBasis,
) -> [f64; 3] {
    let relative = std::array::from_fn(|axis| point[axis] - camera[axis]);
    [
        dot(relative, basis.0),
        dot(relative, basis.1),
        dot(relative, basis.2),
    ]
}

fn to_gpu_position(camera_point: [f64; 3]) -> Option<[f32; 3]> {
    // Bevy's camera looks along -Z. Keeping this final conversion camera-local
    // makes GPU coordinates match the camera-relative coordinates used by the
    // workbench projection and grid code.
    let gpu = [
        camera_point[0] as f32,
        camera_point[1] as f32,
        -camera_point[2] as f32,
    ];
    gpu.iter()
        .all(|coordinate| coordinate.is_finite())
        .then_some(gpu)
}

fn clip_polygon(
    polygon: &[CameraVertex],
    plane: [f64; 4],
    output: &mut [CameraVertex; MAX_CAMERA_POLYGON_POINTS],
) -> usize {
    if polygon.is_empty() {
        return 0;
    }
    let distance = |vertex: CameraVertex| {
        plane[0] * vertex.position[0]
            + plane[1] * vertex.position[1]
            + plane[2] * vertex.position[2]
            + plane[3]
    };
    let mut output_len = 0;
    let mut previous = *polygon.last().unwrap();
    let mut previous_distance = distance(previous);
    let mut previous_inside = previous_distance >= 0.0;
    for current in polygon.iter().copied() {
        let current_distance = distance(current);
        let current_inside = current_distance >= 0.0;
        if current_inside != previous_inside {
            output[output_len] = if previous_inside {
                interpolate_camera_vertex(previous, current, previous_distance, current_distance)
            } else {
                interpolate_camera_vertex(current, previous, current_distance, previous_distance)
            };
            output_len += 1;
        }
        if current_inside {
            output[output_len] = current;
            output_len += 1;
        }
        previous = current;
        previous_distance = current_distance;
        previous_inside = current_inside;
    }
    debug_assert!(output_len <= MAX_CAMERA_POLYGON_POINTS);
    output_len
}

fn clip_segment(
    mut start: CameraVertex,
    mut end: CameraVertex,
    planes: &[[f64; 4]],
) -> Option<(CameraVertex, CameraVertex)> {
    for plane in planes {
        let start_distance = plane_distance(start.position, *plane);
        let end_distance = plane_distance(end.position, *plane);
        let start_inside = start_distance >= 0.0;
        let end_inside = end_distance >= 0.0;
        if !start_inside && !end_inside {
            return None;
        }
        if start_inside != end_inside {
            let intersection = if start_inside {
                interpolate_camera_vertex(start, end, start_distance, end_distance)
            } else {
                interpolate_camera_vertex(end, start, end_distance, start_distance)
            };
            if start_inside {
                end = intersection;
            } else {
                start = intersection;
            }
        }
    }
    Some((start, end))
}

fn interpolate_camera_vertex(
    inside: CameraVertex,
    outside: CameraVertex,
    inside_distance: f64,
    outside_distance: f64,
) -> CameraVertex {
    let fraction = (inside_distance / (inside_distance - outside_distance)).clamp(0.0, 1.0);
    CameraVertex {
        position: std::array::from_fn(|axis| {
            inside.position[axis] + (outside.position[axis] - inside.position[axis]) * fraction
        }),
        color: std::array::from_fn(|channel| {
            (f64::from(inside.color[channel])
                + (f64::from(outside.color[channel]) - f64::from(inside.color[channel])) * fraction)
                as f32
        }),
    }
}

fn plane_distance(point: [f64; 3], plane: [f64; 4]) -> f64 {
    plane[0] * point[0] + plane[1] * point[1] + plane[2] * point[2] + plane[3]
}

fn dot(first: [f64; 3], second: [f64; 3]) -> f64 {
    (0..3).map(|axis| first[axis] * second[axis]).sum()
}
